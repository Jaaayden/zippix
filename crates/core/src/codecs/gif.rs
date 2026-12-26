use std::io::Cursor;

use gif::{DisposalMethod, Encoder, Frame, Repeat};
use rgb::FromSlice;

use crate::resize::resize_image;
use crate::{CompressOptions, CompressOutcome, CompressionMode, DecodedImage, ImageFormat, ZippixError};

const MAX_GIF_DIM: u32 = u16::MAX as u32;
const MAX_GIF_FRAMES: usize = 2000;
const MAX_GIF_CANVAS_TOTAL_BYTES: usize = 512 * 1024 * 1024;

struct ComposedFrame {
    rgba: Vec<u8>,
    delay: u16,
}

fn check_gif_dims(width: u32, height: u32, ctx: &str) -> Result<(), ZippixError> {
    if width == 0 || height == 0 || width > MAX_GIF_DIM || height > MAX_GIF_DIM {
        return Err(ZippixError::Encode(format!(
            "GIF {ctx} dimensions out of range (1..={MAX_GIF_DIM}): got {width}x{height}"
        )));
    }
    Ok(())
}

fn decode_all_frames(input: &[u8]) -> Result<(u32, u32, Vec<ComposedFrame>, Repeat), ZippixError> {
    let mut opts = gif::DecodeOptions::new();
    opts.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = opts
        .read_info(Cursor::new(input))
        .map_err(|e| ZippixError::Decode(format!("GIF decoder init failed: {e}")))?;

    let width = decoder.width() as u32;
    let height = decoder.height() as u32;
    if width == 0 || height == 0 || width > MAX_GIF_DIM || height > MAX_GIF_DIM {
        return Err(ZippixError::Decode(format!(
            "GIF dimensions out of range (1..={MAX_GIF_DIM}): got {width}x{height}"
        )));
    }
    let repeat = decoder.repeat();
    let canvas_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|v| v.checked_mul(4))
        .ok_or_else(|| ZippixError::Decode("GIF canvas buffer size overflow".into()))?;
    if canvas_len > MAX_GIF_CANVAS_TOTAL_BYTES {
        return Err(ZippixError::Decode(format!(
            "GIF canvas exceeds memory limit ({}x{})",
            width, height
        )));
    }
    let mut canvas = vec![0u8; canvas_len];
    let mut frames = Vec::new();
    let mut cumulative_bytes = 0usize;

    while let Some(frame) = decoder
        .read_next_frame()
        .map_err(|e| ZippixError::Decode(format!("GIF frame read failed: {e}")))?
    {
        if frames.len() >= MAX_GIF_FRAMES {
            return Err(ZippixError::Decode(format!(
                "GIF exceeds frame limit ({MAX_GIF_FRAMES} frames)"
            )));
        }
        cumulative_bytes = cumulative_bytes
            .checked_add(canvas_len)
            .ok_or_else(|| ZippixError::Decode("GIF frame memory overflow".into()))?;
        if cumulative_bytes > MAX_GIF_CANVAS_TOTAL_BYTES {
            return Err(ZippixError::Decode(
                "GIF decoded frames exceed memory limit (512 MiB)".into(),
            ));
        }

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
        return Err(ZippixError::Decode("GIF contains no image frames".into()));
    }

    Ok((width, height, frames, repeat))
}

pub fn decode_first_frame(input: &[u8]) -> Result<DecodedImage, ZippixError> {
    let mut opts = gif::DecodeOptions::new();
    opts.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = opts
        .read_info(Cursor::new(input))
        .map_err(|e| ZippixError::Decode(format!("GIF decoder init failed: {e}")))?;

    let width = decoder.width() as u32;
    let height = decoder.height() as u32;
    if width == 0 || height == 0 || width > MAX_GIF_DIM || height > MAX_GIF_DIM {
        return Err(ZippixError::Decode(format!(
            "GIF dimensions out of range (1..={MAX_GIF_DIM}): got {width}x{height}"
        )));
    }
    let canvas_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|v| v.checked_mul(4))
        .ok_or_else(|| ZippixError::Decode("GIF canvas buffer size overflow".into()))?;
    if canvas_len > MAX_GIF_CANVAS_TOTAL_BYTES {
        return Err(ZippixError::Decode(format!(
            "GIF canvas exceeds memory limit ({width}x{height})"
        )));
    }
    let Some(frame) = decoder
        .read_next_frame()
        .map_err(|e| ZippixError::Decode(format!("GIF frame read failed: {e}")))?
    else {
        return Err(ZippixError::Decode("GIF contains no image frames".into()));
    };

    let mut canvas = vec![0u8; canvas_len];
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
            if frame.buffer[src_idx + 3] > 0 {
                canvas[dst_idx..dst_idx + 4].copy_from_slice(&frame.buffer[src_idx..src_idx + 4]);
            }
        }
    }

    Ok(DecodedImage {
        width,
        height,
        rgba: canvas,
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

    let mut liq = imagequant::new();
    liq.set_speed(speed)
        .map_err(|e| ZippixError::Encode(format!("GIF quantizer config failed: {e}")))?;
    liq.set_quality(min_q, max_q)
        .map_err(|e| ZippixError::Encode(format!("GIF quantizer quality failed: {e}")))?;

    let mut iq_img = liq
        .new_image_borrowed(rgba.as_rgba(), width as usize, height as usize, 0.0)
        .map_err(|e| ZippixError::Encode(format!("GIF quantizer image failed: {e}")))?;
    let mut res = match liq.quantize(&mut iq_img) {
        Ok(r) => r,
        Err(_) => {
            liq.set_quality(0, max_q.max(40)).ok();
            liq.quantize(&mut iq_img)
                .map_err(|e| ZippixError::Encode(format!("GIF quantization failed: {e}")))?
        }
    };
    res.set_dithering_level(if strength == 0 { 0.9 } else { 0.7 }).ok();
    let (palette, indexed) = res
        .remapped(&mut iq_img)
        .map_err(|e| ZippixError::Encode(format!("GIF palette remap failed: {e}")))?;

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
    check_gif_dims(img.width, img.height, "encode")?;
    let mut out = Vec::new();
    {
        let mut encoder = Encoder::new(&mut out, img.width as u16, img.height as u16, &[])
            .map_err(|e| ZippixError::Encode(format!("GIF encoder init failed: {e}")))?;
        let frame = quantize_rgba_to_gif_frame(&img.rgba, img.width, img.height, 10, strength)?;
        encoder
            .write_frame(&frame)
            .map_err(|e| ZippixError::Encode(format!("GIF frame write failed: {e}")))?;
    }
    Ok(out)
}

pub fn compress_animated(input: &[u8], opts: &CompressOptions) -> Result<CompressOutcome, ZippixError> {
    Ok(compress_animated_with_thumbnail(input, opts, None)?.0)
}

pub(crate) fn compress_animated_with_thumbnail(
    input: &[u8],
    opts: &CompressOptions,
    thumb_max_dim: Option<u32>,
) -> Result<(CompressOutcome, Option<crate::ThumbnailBytes>), ZippixError> {
    let (orig_w, orig_h, frames, repeat) = decode_all_frames(input)?;
    let thumbnail = thumb_max_dim.and_then(|dim| {
        if input.len() <= 32 * 1024 {
            Some(crate::ThumbnailBytes {
                bytes: input.to_vec(),
                mime: "image/gif",
            })
        } else {
            crate::make_thumbnail_jpeg_from_rgba(&frames[0].rgba, orig_w, orig_h, dim)
                .ok()
                .map(|bytes| crate::ThumbnailBytes {
                    bytes,
                    mime: "image/jpeg",
                })
        }
    });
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
        check_gif_dims(out_w, out_h, "output")?;

        let mut encoder = Encoder::new(&mut encoded, out_w as u16, out_h as u16, &[])
            .map_err(|e| ZippixError::Encode(format!("GIF encoder init failed: {e}")))?;
        encoder
            .set_repeat(repeat)
            .map_err(|e| ZippixError::Encode(format!("GIF set repeat failed: {e}")))?;

        let frame_count = resized_frames.len();
        for (img, delay) in resized_frames {
            let mut frame = quantize_rgba_to_gif_frame(&img.rgba, img.width, img.height, delay, strength)?;
            if frame_count > 1 {
                frame.dispose = DisposalMethod::Background;
            }
            encoder
                .write_frame(&frame)
                .map_err(|e| ZippixError::Encode(format!("GIF frame write failed: {e}")))?;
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

    Ok((
        CompressOutcome {
            bytes: final_bytes,
            input_format: ImageFormat::Gif,
            output_format: ImageFormat::Gif,
            original_width: orig_w,
            original_height: orig_h,
            output_width: out_w,
            output_height: out_h,
            skipped_no_savings: skipped,
            note: None,
        },
        thumbnail,
    ))
}
