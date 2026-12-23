use std::io::Cursor;

use gif::{Encoder as GifEncoder, Frame, Repeat};
use png::{BitDepth, ColorType, Encoder as PngEncoder};
use zippix_core::{
    compress_bytes, detect_format, CompressOptions, CompressionMode, DecodedImage, ImageFormat,
    ResizeMode, ResizeOptions, TargetFormat, ZippixError,
};

fn make_gradient_rgba(width: u32, height: u32, with_alpha: bool) -> DecodedImage {
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let r = ((x * 255) / width.max(1)) as u8;
            let g = ((y * 255) / height.max(1)) as u8;
            let b = (((x ^ y) * 3) & 0xFF) as u8;
            let a = if with_alpha && x < width / 4 {
                ((x * 255) / (width / 4).max(1)) as u8
            } else {
                255
            };
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }
    DecodedImage {
        width,
        height,
        rgba,
    }
}

fn encode_raw_png(img: &DecodedImage) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = PngEncoder::new(&mut out, img.width, img.height);
        enc.set_color(ColorType::Rgba);
        enc.set_depth(BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&img.rgba).unwrap();
    }
    out
}

fn make_animated_gif(width: u16, height: u16) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let color_map = &[255, 0, 0, 0, 128, 255, 255, 255, 0];
        let mut enc = GifEncoder::new(&mut out, width, height, color_map).unwrap();
        enc.set_repeat(Repeat::Infinite).unwrap();
        for i in 0..3u8 {
            let mut pixels = vec![0u8; (width as usize) * (height as usize)];
            for y in 0..height as usize {
                for x in 0..width as usize {
                    pixels[y * width as usize + x] = ((x / 8 + y / 8 + i as usize) % 3) as u8;
                }
            }
            let mut frame = Frame::from_indexed_pixels(width, height, pixels, None);
            frame.delay = 10;
            enc.write_frame(&frame).unwrap();
        }
    }
    out
}

#[test]
fn detect_magic_formats() {
    let png = encode_raw_png(&make_gradient_rgba(16, 16, true));
    assert_eq!(detect_format(&png, None), Some(ImageFormat::Png));
    let gif = make_animated_gif(32, 32);
    assert_eq!(detect_format(&gif, None), Some(ImageFormat::Gif));
    let svg = br#"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"></svg>"#;
    assert_eq!(detect_format(svg, None), Some(ImageFormat::Svg));
}

#[test]
fn png_quantization_saves_significantly_and_is_monotonic() {
    // Photo-like RGBA PNG (smooth gradient + subtle sensor grain + alpha border)
    let (w, h) = (320u32, 240u32);
    let mut seed: u32 = 0x1234_5678;
    let mut next_noise = || -> i32 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((seed >> 24) as i32) % 15 - 7
    };
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let fy = y as f32 / h as f32;
            let wave = ((fx * 9.0).sin() * (fy * 7.0).cos() * 45.0) as i32;
            let r = (100 + (fx * 120.0) as i32 + wave + next_noise()).clamp(0, 255) as u8;
            let g = (110 + (fy * 110.0) as i32 - wave / 2 + next_noise()).clamp(0, 255) as u8;
            let b = (160 - (fx * 70.0) as i32 + wave / 3 + next_noise()).clamp(0, 255) as u8;
            let a = if x < 12 || x >= w - 12 || y < 12 || y >= h - 12 {
                180
            } else {
                255
            };
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }
    let raw = encode_raw_png(&DecodedImage { width: w, height: h, rgba });

    let s0 = compress_bytes(
        &raw,
        Some("test.png"),
        &CompressOptions {
            mode: CompressionMode::Strength { value: 0 },
            ..Default::default()
        },
    )
    .unwrap();
    let s2 = compress_bytes(
        &raw,
        Some("test.png"),
        &CompressOptions {
            mode: CompressionMode::Strength { value: 2 },
            ..Default::default()
        },
    )
    .unwrap();
    let s8 = compress_bytes(
        &raw,
        Some("test.png"),
        &CompressOptions {
            mode: CompressionMode::Strength { value: 8 },
            ..Default::default()
        },
    )
    .unwrap();

    eprintln!(
        "PNG sizes: raw={} s0={} s2={} s8={}",
        raw.len(),
        s0.bytes.len(),
        s2.bytes.len(),
        s8.bytes.len()
    );
    assert!(s2.bytes.len() < raw.len(), "PNG strength 2 should shrink");
    assert!(
        s2.bytes.len() < s0.bytes.len(),
        "quantized PNG ({}) should be smaller than lossless ({})",
        s2.bytes.len(),
        s0.bytes.len()
    );
    assert!(
        s8.bytes.len() <= s2.bytes.len(),
        "higher strength ({}) should not be larger than lower ({})",
        s8.bytes.len(),
        s2.bytes.len()
    );
}

#[test]
fn jpeg_compression_and_target_size() {
    let img = make_gradient_rgba(320, 240, false);
    let jpg = zippix_core::codecs::jpeg::encode(&img, 96).unwrap();
    assert_eq!(detect_format(&jpg, None), Some(ImageFormat::Jpeg));

    let s2 = compress_bytes(
        &jpg,
        Some("photo.jpg"),
        &CompressOptions {
            mode: CompressionMode::Strength { value: 2 },
            ..Default::default()
        },
    )
    .unwrap();
    let s8 = compress_bytes(
        &jpg,
        Some("photo.jpg"),
        &CompressOptions {
            mode: CompressionMode::Strength { value: 8 },
            ..Default::default()
        },
    )
    .unwrap();
    assert!(s8.bytes.len() <= s2.bytes.len());

    let target = 8 * 1024;
    let fitted = compress_bytes(
        &jpg,
        Some("photo.jpg"),
        &CompressOptions {
            mode: CompressionMode::TargetSize { max_bytes: target },
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        (fitted.bytes.len() as u64) <= target,
        "got {} > {}",
        fitted.bytes.len(),
        target
    );

    let impossible = compress_bytes(
        &jpg,
        Some("photo.jpg"),
        &CompressOptions {
            mode: CompressionMode::TargetSize { max_bytes: 50 },
            ..Default::default()
        },
    );
    assert!(matches!(
        impossible,
        Err(ZippixError::CannotReachTargetSize { .. })
    ));
}

#[test]
fn resize_modes_exact_dimensions() {
    let raw = encode_raw_png(&make_gradient_rgba(200, 100, false));

    let contain = compress_bytes(
        &raw,
        Some("a.png"),
        &CompressOptions {
            resize: ResizeOptions {
                width: Some(100),
                height: Some(100),
                keep_aspect_ratio: true,
                mode: ResizeMode::Contain,
            },
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((contain.output_width, contain.output_height), (100, 50));

    let stretch = compress_bytes(
        &raw,
        Some("a.png"),
        &CompressOptions {
            resize: ResizeOptions {
                width: Some(80),
                height: Some(80),
                keep_aspect_ratio: false,
                mode: ResizeMode::Stretch,
            },
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((stretch.output_width, stretch.output_height), (80, 80));

    let crop = compress_bytes(
        &raw,
        Some("a.png"),
        &CompressOptions {
            resize: ResizeOptions {
                width: Some(80),
                height: Some(80),
                keep_aspect_ratio: false,
                mode: ResizeMode::Crop,
            },
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((crop.output_width, crop.output_height), (80, 80));
}

#[test]
fn webp_and_avif_roundtrip() {
    let raw = encode_raw_png(&make_gradient_rgba(128, 96, true));

    let webp = compress_bytes(
        &raw,
        Some("a.png"),
        &CompressOptions {
            target_format: TargetFormat::Webp,
            mode: CompressionMode::Strength { value: 3 },
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(webp.output_format, ImageFormat::Webp);
    assert_eq!(detect_format(&webp.bytes, None), Some(ImageFormat::Webp));

    let avif = compress_bytes(
        &raw,
        Some("a.png"),
        &CompressOptions {
            target_format: TargetFormat::Avif,
            mode: CompressionMode::Strength { value: 4 },
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(avif.output_format, ImageFormat::Avif);
    assert_eq!(detect_format(&avif.bytes, None), Some(ImageFormat::Avif));

    let back = compress_bytes(
        &avif.bytes,
        Some("a.avif"),
        &CompressOptions {
            target_format: TargetFormat::Png,
            mode: CompressionMode::Strength { value: 0 },
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((back.output_width, back.output_height), (128, 96));
}

#[test]
fn gif_animation_preserved() {
    let gif_bytes = make_animated_gif(64, 64);
    let out = compress_bytes(
        &gif_bytes,
        Some("anim.gif"),
        &CompressOptions {
            mode: CompressionMode::Strength { value: 5 },
            ..Default::default()
        },
    )
    .unwrap();
    let mut dec = gif::Decoder::new(Cursor::new(&out.bytes)).unwrap();
    let mut count = 0;
    while dec.read_next_frame().unwrap().is_some() {
        count += 1;
    }
    assert_eq!(count, 3, "animated GIF should preserve all 3 frames");
}

#[test]
fn svg_optimize_and_rasterize() {
    let svg = br##"<?xml version="1.0" encoding="UTF-8"?>
    <svg xmlns="http://www.w3.org/2000/svg" width="120" height="80" viewBox="0 0 120.0000 80.0000">
        <!-- Huge redundant comment to strip out -->
        <title>Sample</title>
        <g></g>
        <path d="M 10.123456 20.987654 L 100.555555 60.444444 Z" fill="#1677ff" />
    </svg>"##;

    let opt = compress_bytes(
        svg,
        Some("logo.svg"),
        &CompressOptions {
            mode: CompressionMode::Strength { value: 4 },
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(opt.output_format, ImageFormat::Svg);
    assert!(opt.bytes.len() < svg.len());

    let png = compress_bytes(
        svg,
        Some("logo.svg"),
        &CompressOptions {
            target_format: TargetFormat::Png,
            resize: ResizeOptions {
                width: Some(240),
                height: None,
                keep_aspect_ratio: true,
                mode: ResizeMode::Contain,
            },
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(png.output_format, ImageFormat::Png);
    assert_eq!((png.output_width, png.output_height), (240, 160));
}

#[test]
fn huge_width_jpeg_over_16384_and_webp_limit() {
    let img = make_gradient_rgba(18_041, 16, false);
    let jpg = zippix_core::codecs::jpeg::encode(&img, 75).unwrap();
    assert_eq!(detect_format(&jpg, None), Some(ImageFormat::Jpeg));

    let same_jpg = compress_bytes(
        &jpg,
        Some("panorama.jpg"),
        &CompressOptions {
            target_format: TargetFormat::Jpeg,
            mode: CompressionMode::Strength { value: 2 },
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(same_jpg.output_format, ImageFormat::Jpeg);
    assert_eq!((same_jpg.output_width, same_jpg.output_height), (18_041, 16));

    // Direct WebP > 16383 px must fail cleanly with a clear error instead of panicking
    let webp_err = compress_bytes(
        &jpg,
        Some("panorama.jpg"),
        &CompressOptions {
            target_format: TargetFormat::Webp,
            mode: CompressionMode::Strength { value: 2 },
            ..Default::default()
        },
    );
    assert!(matches!(webp_err, Err(ZippixError::Encode(_))));

    // Resized WebP <= 16383 px must succeed
    let webp_ok = compress_bytes(
        &jpg,
        Some("panorama.jpg"),
        &CompressOptions {
            target_format: TargetFormat::Webp,
            mode: CompressionMode::Strength { value: 2 },
            resize: ResizeOptions {
                width: Some(4096),
                height: None,
                keep_aspect_ratio: true,
                mode: ResizeMode::Contain,
            },
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(webp_ok.output_format, ImageFormat::Webp);
    assert_eq!(webp_ok.output_width, 4096);
}

#[cfg(all(target_os = "macos", feature = "native-heic-macos"))]
#[test]
fn macos_heic_roundtrip() {
    let raw = encode_raw_png(&make_gradient_rgba(128, 96, false));
    let heic = compress_bytes(
        &raw,
        Some("a.png"),
        &CompressOptions {
            target_format: TargetFormat::Heic,
            mode: CompressionMode::Strength { value: 3 },
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(heic.output_format, ImageFormat::Heic);
    assert_eq!(detect_format(&heic.bytes, None), Some(ImageFormat::Heic));

    let jpg = compress_bytes(
        &heic.bytes,
        Some("a.heic"),
        &CompressOptions {
            target_format: TargetFormat::Jpeg,
            mode: CompressionMode::Strength { value: 2 },
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(jpg.output_format, ImageFormat::Jpeg);
    assert_eq!((jpg.output_width, jpg.output_height), (128, 96));
}
