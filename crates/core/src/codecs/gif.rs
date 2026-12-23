use std::io::Cursor;

use gif::{DisposalMethod, Encoder, Frame, Repeat};

use crate::resize::resize_image;
use crate::{CompressOptions, CompressOutcome, CompressionMode, DecodedImage, ImageFormat, ZippixError};

struct ComposedFrame {
    rgba: Vec<u8>,
    delay: u16,
}

fn decode_all_frames(input: &[u8]) -> Result<(u32, u32, Vec<ComposedFrame>, Repeat), ZippixError> {
    let mut opts = gif::DecodeOptions::new();
    opts.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = opts
        .read_info(Cursor::new(input))
        .map_err(|e| ZippixError::Decode(format!("GIF 解码初始化失败：{e}")))?;

    let width = decoder.width() as u32;
    let height = decoder.height() as u32;
    let repeat = decoder.repeat();
    let canvas_len = (width as usize) * (height as usize) * 4;
    let mut canvas = vec![0u8; canvas_len];
    let mut frames = Vec::new();

    while let Some(frame) = decoder
        .read_next_frame()
        .map_err(|e| ZippixError::Decode(format!("GIF 读取帧失败：{e}")))?
    {
        let prev_canvas = if frame.dispose == DisposalMethod::Previous {
            Some(canvas.clone())
        } else {
            None
        };

        let left = frame.left as usize;
        let top = frame.top as usize;
        let fw = frame.width as usize;
        let fh = frame.height as usize;

        for y in 0..fh {
            let cy = top + y;
            if cy >= height as usize {
                continue;
            }
            for x in 0..fw {
                let cx = left + x;
                if cx >= width as usize {
                    continue;
                }
                let src_idx = (y * fw + x) * 4;
                let dst_idx = (cy * width as usize + cx) * 4;
                let a = frame.buffer[src_idx + 3];
                if a > 0 {
                    canvas[dst_idx..dst_idx + 4]
                        .copy_from_slice(&frame.buffer[src_idx..src_idx + 4]);
                }
            }
        }

        frames.push(ComposedFrame {
            rgba: canvas.clone(),
            delay: frame.delay,
        });

        match frame.dispose {
            DisposalMethod::Background => {
                for y in 0..fh {
                    let cy = top + y;
                    if cy >= height as usize {
                        continue;
                    }
                    for x in 0..fw {
                        let cx = left + x;
                        if cx >= width as usize {
                            continue;
                        }
                        let dst_idx = (cy * width as usize + cx) * 4;
                        canvas[dst_idx..dst_idx + 4].copy_from_slice(&[0, 0, 0, 0]);
                    }
                }
            }
            DisposalMethod::Previous => {
                if let Some(prev) = prev_canvas {
                    canvas = prev;
                }
            }
            _ => {}
        }
    }

    if frames.is_empty() {
        return Err(ZippixError::Decode("GIF 不包含任何图像帧".into()));
    }

    Ok((width, height, frames, repeat))
}

pub fn decode_first_frame(input: &[u8]) -> Result<DecodedImage, ZippixError> {
    let (width, height, mut frames, _) = decode_all_frames(input)?;
    let first = frames.remove(0);
    Ok(DecodedImage {
        width,
        height,
        rgba: first.rgba,
    })
}

fn strength_to_gif_params(strength: u8) -> (u8, u8, i32) {
    // (min_q, max_q, imagequant speed)
    match strength {
        0 => (90, 100, 5),
        1 => (82, 98, 5),
        2 => (72, 92, 5),
        3 => (62, 85, 5),
        4 => (52, 78, 5),
        5 => (42, 70, 5),
        6 => (34, 62, 6),
        7 => (26, 54, 6),
        8 => (18, 46, 6),
        9 => (10, 38, 7),
        _ => (0, 30, 7),
    }
}

fn quantize_rgba_to_gif_frame(
    rgba: &[u8],
    width: u32,
    height: u32,
    delay: u16,
    strength: u8,
) -> Result<Frame<'static>, ZippixError> {
    let (min_q, max_q, speed) = strength_to_gif_params(strength);
    let pixels: Vec<imagequant::RGBA> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| imagequant::RGBA::new(p[0], p[1], p[2], p[3]))
        .collect();

    let mut liq = imagequant::new();
    liq.set_speed(speed)
        .map_err(|e| ZippixError::Encode(format!("GIF 量化配置失败：{e}")))?;
    liq.set_quality(min_q, max_q)
        .map_err(|e| ZippixError::Encode(format!("GIF 量化质量设置失败：{e}")))?;

    let mut iq_img = liq
        .new_image(pixels, width as usize, height as usize, 0.0)
        .map_err(|e| ZippixError::Encode(format!("GIF 量化建图失败：{e}")))?;
    let mut res = match liq.quantize(&mut iq_img) {
        Ok(r) => r,
        Err(_) => {
            liq.set_quality(0, max_q.max(40)).ok();
            liq.quantize(&mut iq_img)
                .map_err(|e| ZippixError::Encode(format!("GIF 量化失败：{e}")))?
        }
    };
    res.set_dithering_level(if strength == 0 { 0.9 } else { 0.7 }).ok();
    let (palette, indexed) = res
        .remapped(&mut iq_img)
        .map_err(|e| ZippixError::Encode(format!("GIF 调色板映射失败：{e}")))?;

    let mut flat_palette = Vec::with_capacity(palette.len() * 3);
    let mut transparent = None;
    for (idx, c) in palette.iter().enumerate() {
        flat_palette.push(c.r);
        flat_palette.push(c.g);
        flat_palette.push(c.b);
        if transparent.is_none() && c.a < 128 {
            transparent = Some(idx as u8);
        }
    }

    let mut frame = Frame::from_palette_pixels(
        width as u16,
        height as u16,
        indexed,
        flat_palette,
        transparent,
    );
    frame.delay = delay;
    frame.dispose = DisposalMethod::Keep;
    Ok(frame)
}

pub fn encode_single_frame(img: &DecodedImage, strength: u8) -> Result<Vec<u8>, ZippixError> {
    let mut out = Vec::new();
    {
        let mut encoder = Encoder::new(&mut out, img.width as u16, img.height as u16, &[])
            .map_err(|e| ZippixError::Encode(format!("GIF 编码初始化失败：{e}")))?;
        let frame = quantize_rgba_to_gif_frame(&img.rgba, img.width, img.height, 10, strength)?;
        encoder
            .write_frame(&frame)
            .map_err(|e| ZippixError::Encode(format!("GIF 写帧失败：{e}")))?;
    }
    Ok(out)
}

pub fn compress_animated(input: &[u8], opts: &CompressOptions) -> Result<CompressOutcome, ZippixError> {
    let (orig_w, orig_h, frames, repeat) = decode_all_frames(input)?;
    let strength = match opts.mode {
        CompressionMode::Strength { value } => value.min(10),
        CompressionMode::TargetSize { .. } => 5,
    };

    let mut out_w = orig_w;
    let mut out_h = orig_h;
    let mut encoded = Vec::new();

    {
        // Resize first frame to compute actual output dims
        let resized_frames: Vec<(DecodedImage, u16)> = frames
            .into_iter()
            .map(|f| {
                let decoded = DecodedImage {
                    width: orig_w,
                    height: orig_h,
                    rgba: f.rgba,
                };
                let r = resize_image(&decoded, &opts.resize)?;
                Ok((r, f.delay))
            })
            .collect::<Result<Vec<_>, ZippixError>>()?;

        if let Some((first, _)) = resized_frames.first() {
            out_w = first.width;
            out_h = first.height;
        }

        let mut encoder = Encoder::new(&mut encoded, out_w as u16, out_h as u16, &[])
            .map_err(|e| ZippixError::Encode(format!("GIF 编码初始化失败：{e}")))?;
        encoder
            .set_repeat(repeat)
            .map_err(|e| ZippixError::Encode(format!("GIF 设置循环失败：{e}")))?;

        let frame_count = resized_frames.len();
        for (img, delay) in resized_frames {
            let mut frame = quantize_rgba_to_gif_frame(&img.rgba, img.width, img.height, delay, strength)?;
            if frame_count > 1 {
                frame.dispose = DisposalMethod::Background;
            }
            encoder
                .write_frame(&frame)
                .map_err(|e| ZippixError::Encode(format!("GIF 写帧失败：{e}")))?;
        }
    }

    let no_resize = out_w == orig_w && out_h == orig_h;
    let skipped = no_resize && encoded.len() >= input.len();
    let final_bytes = if skipped { input.to_vec() } else { encoded };

    if let CompressionMode::TargetSize { max_bytes } = opts.mode {
        if (final_bytes.len() as u64) > max_bytes {
            return Err(ZippixError::CannotReachTargetSize {
                smallest_bytes: final_bytes.len() as u64,
                target_bytes: max_bytes,
            });
        }
    }

    Ok(CompressOutcome {
        bytes: final_bytes,
        input_format: ImageFormat::Gif,
        output_format: ImageFormat::Gif,
        original_width: orig_w,
        original_height: orig_h,
        output_width: out_w,
        output_height: out_h,
        skipped_no_savings: skipped,
        note: None,
    })
}
