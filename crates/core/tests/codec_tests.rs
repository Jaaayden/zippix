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

fn make_test_tiff_exif(orientation: u16, make: &str) -> Vec<u8> {
    let mut make_bytes = make.as_bytes().to_vec();
    make_bytes.push(0); // null terminator
    let mut tiff = Vec::new();
    // Little-endian TIFF header
    tiff.extend_from_slice(b"II");
    tiff.extend_from_slice(&42u16.to_le_bytes());
    tiff.extend_from_slice(&8u32.to_le_bytes()); // IFD0 offset
    // IFD0: 2 entries (0x010F Make, 0x0112 Orientation)
    tiff.extend_from_slice(&2u16.to_le_bytes());
    let data_offset = (8 + 2 + 2 * 12 + 4) as u32;
    // Entry 0: Make (0x010F), ASCII (2)
    tiff.extend_from_slice(&0x010Fu16.to_le_bytes());
    tiff.extend_from_slice(&2u16.to_le_bytes());
    tiff.extend_from_slice(&(make_bytes.len() as u32).to_le_bytes());
    if make_bytes.len() <= 4 {
        let mut inline = [0u8; 4];
        inline[..make_bytes.len()].copy_from_slice(&make_bytes);
        tiff.extend_from_slice(&inline);
    } else {
        tiff.extend_from_slice(&data_offset.to_le_bytes());
    }
    // Entry 1: Orientation (0x0112), SHORT (3), count 1
    tiff.extend_from_slice(&0x0112u16.to_le_bytes());
    tiff.extend_from_slice(&3u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&orientation.to_le_bytes());
    tiff.extend_from_slice(&0u16.to_le_bytes());
    // Next IFD offset = 0
    tiff.extend_from_slice(&0u32.to_le_bytes());
    if make_bytes.len() > 4 {
        tiff.extend_from_slice(&make_bytes);
    }
    tiff
}

fn make_synthetic_srgb_icc() -> Vec<u8> {
    // Minimal 128-byte+ ICC header with valid magic 'acsp', RGB data space, and Display tag
    let mut icc = vec![0u8; 128 + 16];
    let len = icc.len() as u32;
    icc[0..4].copy_from_slice(&len.to_be_bytes());
    icc[12..16].copy_from_slice(b"mntr"); // Device class: Display
    icc[16..20].copy_from_slice(b"RGB "); // Color space: RGB
    icc[20..24].copy_from_slice(b"XYZ "); // PCS: XYZ
    icc[36..40].copy_from_slice(b"acsp"); // ICC signature
    icc[68..72].copy_from_slice(&0x0000_f6d6u32.to_be_bytes()); // D50 X
    icc[72..76].copy_from_slice(&0x0001_0000u32.to_be_bytes()); // D50 Y
    icc[76..80].copy_from_slice(&0x0000_d32du32.to_be_bytes()); // D50 Z
    // Tag count = 0 (at offset 128)
    icc[128..132].copy_from_slice(&0u32.to_be_bytes());
    icc
}

fn read_exif_make_and_orientation(bytes: &[u8]) -> Option<(Option<String>, Option<u16>)> {
    let reader = exif::Reader::new();
    let data = reader.read_from_container(&mut Cursor::new(bytes)).ok()?;
    let make = data
        .get_field(exif::Tag::Make, exif::In::PRIMARY)
        .map(|f| f.display_value().to_string().trim_matches('"').to_string());
    let orient = data
        .get_field(exif::Tag::Orientation, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .map(|v| v as u16);
    Some((make, orient))
}

#[test]
fn exif_reinjected_with_orientation_reset_and_icc_preserved() {
    let img = make_gradient_rgba(120, 80, false);
    let exif_raw = make_test_tiff_exif(6, "ZippixCam");
    let icc_raw = make_synthetic_srgb_icc();

    let src_jpg = zippix_core::codecs::jpeg::encode_with_meta(
        &img,
        92,
        &zippix_core::EncodeMetadata {
            exif: Some(exif_raw.clone()),
            icc_profile: Some(icc_raw.clone()),
        },
    )
    .unwrap();

    // 1. Default options: preserve_exif=false, preserve_icc=true
    let jpg_default = compress_bytes(&src_jpg, Some("p.jpg"), &CompressOptions::default()).unwrap();
    assert_eq!((jpg_default.output_width, jpg_default.output_height), (80, 120));
    assert!(read_exif_make_and_orientation(&jpg_default.bytes).is_none());
    assert_eq!(
        zippix_core::metadata::extract_icc_profile(&jpg_default.bytes, Some("p.jpg")),
        Some(icc_raw.clone())
    );

    // 2. preserve_exif=true, preserve_icc=false across JPEG / PNG / WebP / AVIF
    let keep_exif_strip_icc = CompressOptions {
        mode: CompressionMode::Strength { value: 2 },
        preserve_exif: true,
        preserve_icc: false,
        ..Default::default()
    };

    let out_jpg = compress_bytes(
        &src_jpg,
        Some("p.jpg"),
        &CompressOptions {
            target_format: TargetFormat::Jpeg,
            ..keep_exif_strip_icc.clone()
        },
    )
    .unwrap();
    assert_eq!((out_jpg.output_width, out_jpg.output_height), (80, 120));
    let (make, orient) = read_exif_make_and_orientation(&out_jpg.bytes).expect("JPEG EXIF");
    assert_eq!(make.as_deref(), Some("ZippixCam"));
    assert_eq!(orient, Some(1), "Orientation must be reset to 1");
    assert!(zippix_core::metadata::extract_icc_profile(&out_jpg.bytes, Some("p.jpg")).is_none());

    let out_png = compress_bytes(
        &src_jpg,
        Some("p.jpg"),
        &CompressOptions {
            target_format: TargetFormat::Png,
            preserve_exif: true,
            preserve_icc: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((out_png.output_width, out_png.output_height), (80, 120));
    let (make, orient) = read_exif_make_and_orientation(&out_png.bytes).expect("PNG EXIF");
    assert_eq!(make.as_deref(), Some("ZippixCam"));
    assert_eq!(orient, Some(1));
    assert_eq!(
        zippix_core::metadata::extract_icc_profile(&out_png.bytes, Some("p.png")),
        Some(icc_raw.clone())
    );

    let out_webp = compress_bytes(
        &src_jpg,
        Some("p.jpg"),
        &CompressOptions {
            target_format: TargetFormat::Webp,
            preserve_exif: true,
            preserve_icc: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((out_webp.output_width, out_webp.output_height), (80, 120));
    let (make, orient) = read_exif_make_and_orientation(&out_webp.bytes).expect("WebP EXIF");
    assert_eq!(make.as_deref(), Some("ZippixCam"));
    assert_eq!(orient, Some(1));
    assert_eq!(
        zippix_core::metadata::extract_icc_profile(&out_webp.bytes, Some("p.webp")),
        Some(icc_raw.clone())
    );

    let out_avif = compress_bytes(
        &src_jpg,
        Some("p.jpg"),
        &CompressOptions {
            target_format: TargetFormat::Avif,
            preserve_exif: true,
            preserve_icc: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((out_avif.output_width, out_avif.output_height), (80, 120));
    let (make, orient) = read_exif_make_and_orientation(&out_avif.bytes).expect("AVIF EXIF");
    assert_eq!(make.as_deref(), Some("ZippixCam"));
    assert_eq!(orient, Some(1));

    // 3. PNG strength 0 lossless path with Orientation=6 must rotate upright & reset orientation
    let png_s0 = compress_bytes(
        &out_png.bytes,
        Some("p.png"),
        &CompressOptions {
            target_format: TargetFormat::Png,
            mode: CompressionMode::Strength { value: 0 },
            preserve_exif: true,
            preserve_icc: false,
            ..Default::default()
        },
    )
    .unwrap();
    let (make, orient) = read_exif_make_and_orientation(&png_s0.bytes).expect("PNG s0 EXIF");
    assert_eq!(make.as_deref(), Some("ZippixCam"));
    assert_eq!(orient, Some(1));
    assert!(zippix_core::metadata::extract_icc_profile(&png_s0.bytes, Some("p.png")).is_none());

    // PNG with Orientation=6 directly should rotate even on strength 0
    let oriented_png = zippix_core::codecs::png::encode_rgba_lossless_with_meta(
        &img,
        &zippix_core::EncodeMetadata {
            exif: Some(exif_raw),
            icc_profile: Some(icc_raw),
        },
    )
    .unwrap();
    let rotated_png = compress_bytes(
        &oriented_png,
        Some("rot.png"),
        &CompressOptions {
            target_format: TargetFormat::Png,
            mode: CompressionMode::Strength { value: 0 },
            preserve_exif: true,
            preserve_icc: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((rotated_png.output_width, rotated_png.output_height), (80, 120));
    let (_, orient) = read_exif_make_and_orientation(&rotated_png.bytes).expect("Rotated PNG EXIF");
    assert_eq!(orient, Some(1));
}

#[cfg(all(target_os = "macos", feature = "native-heic-macos"))]
#[test]
fn macos_heic_preserves_exif_and_normalizes_orientation() {
    let img = make_gradient_rgba(120, 80, false);
    let exif_raw = make_test_tiff_exif(6, "ZippixCam");
    let src_jpg = zippix_core::codecs::jpeg::encode_with_meta(
        &img,
        92,
        &zippix_core::EncodeMetadata {
            exif: Some(exif_raw),
            icc_profile: None,
        },
    )
    .unwrap();

    let heic = compress_bytes(
        &src_jpg,
        Some("p.jpg"),
        &CompressOptions {
            target_format: TargetFormat::Heic,
            mode: CompressionMode::Strength { value: 3 },
            preserve_exif: true,
            preserve_icc: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((heic.output_width, heic.output_height), (80, 120));
    let (make, orient) = read_exif_make_and_orientation(&heic.bytes).expect("HEIC EXIF");
    assert_eq!(make.as_deref(), Some("ZippixCam"));
    assert_eq!(orient, Some(1));
}

#[test]
fn gif_decode_first_frame_and_png_target_size_fast_probe() {
    // Build a 2-frame animated GIF and verify decode_first_frame matches frame 1 dimensions
    let mut gif_bytes = Vec::new();
    {
        let mut enc = gif::Encoder::new(&mut gif_bytes, 16, 12, &[255, 0, 0, 0, 0, 255]).unwrap();
        let f1 = gif::Frame::from_indexed_pixels(16, 12, vec![0u8; 16 * 12], None);
        let f2 = gif::Frame::from_indexed_pixels(16, 12, vec![1u8; 16 * 12], None);
        enc.write_frame(&f1).unwrap();
        enc.write_frame(&f2).unwrap();
    }
    let first = zippix_core::codecs::gif::decode_first_frame(&gif_bytes).unwrap();
    assert_eq!((first.width, first.height), (16, 12));
    assert_eq!(&first.rgba[0..4], &[255, 0, 0, 255]);

    // PNG target-size fast probe + final oxipng on a high-entropy RGBA image
    let mut img = DecodedImage {
        width: 240,
        height: 180,
        rgba: Vec::with_capacity(240 * 180 * 4),
    };
    let mut seed: u32 = 0x1234_5678;
    for y in 0..img.height {
        for x in 0..img.width {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let n = (seed >> 24) as u8;
            let r = ((x * 255 / img.width) as u8).saturating_add(n / 6);
            let g = ((y * 255 / img.height) as u8).saturating_add(n / 6);
            let b = (((x + y) * 127 / (img.width + img.height)) as u8).saturating_add(n / 6);
            let a = if x > 200 { 180 } else { 255 };
            img.rgba.extend_from_slice(&[r, g, b, a]);
        }
    }
    let raw = encode_raw_png(&img);
    let target = (raw.len() as u64) * 2 / 3;
    let fitted = compress_bytes(
        &raw,
        Some("noisy.png"),
        &CompressOptions {
            mode: CompressionMode::TargetSize { max_bytes: target },
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        (fitted.bytes.len() as u64) <= target,
        "PNG target {} exceeded: {} (raw {})",
        target,
        fitted.bytes.len(),
        raw.len()
    );
    assert_eq!(detect_format(&fitted.bytes, None), Some(ImageFormat::Png));
}

#[test]
fn resize_cow_borrows_when_no_resize_needed() {
    let img = make_gradient_rgba(64, 48, false);
    let cow = zippix_core::resize::resize_image_cow(&img, &ResizeOptions::default()).unwrap();
    assert!(matches!(cow, std::borrow::Cow::Borrowed(_)));
    let same = ResizeOptions {
        width: Some(64),
        height: Some(48),
        keep_aspect_ratio: true,
        mode: ResizeMode::Contain,
    };
    let cow2 = zippix_core::resize::resize_image_cow(&img, &same).unwrap();
    assert!(matches!(cow2, std::borrow::Cow::Borrowed(_)));
}

#[test]
fn compress_bytes_with_thumbnail_piggybacks_on_decoded_images() {
    // 1. Oriented JPEG (Orientation=6, 120x80) returns upright JPEG thumbnail (<= 96px, height > width)
    let img = make_gradient_rgba(120, 80, false);
    let exif_raw = make_test_tiff_exif(6, "ZippixCam");
    let src_jpg = zippix_core::codecs::jpeg::encode_with_meta(
        &img,
        92,
        &zippix_core::EncodeMetadata {
            exif: Some(exif_raw),
            icc_profile: None,
        },
    )
    .unwrap();
    let (jpg_out, jpg_thumb) = zippix_core::compress_bytes_with_thumbnail(
        &src_jpg,
        Some("rot.jpg"),
        &CompressOptions {
            mode: CompressionMode::Strength { value: 2 },
            ..Default::default()
        },
        Some(96),
    )
    .unwrap();
    assert_eq!((jpg_out.output_width, jpg_out.output_height), (80, 120));
    let thumb = jpg_thumb.expect("oriented JPEG should produce thumbnail");
    assert_eq!(thumb.mime, "image/jpeg");
    let (decoded_thumb, _) = zippix_core::decode_to_rgba(&thumb.bytes, Some("t.jpg")).unwrap();
    assert!(decoded_thumb.width <= 96 && decoded_thumb.height <= 96);
    assert!(
        decoded_thumb.height > decoded_thumb.width,
        "thumbnail must be upright: {}x{}",
        decoded_thumb.width,
        decoded_thumb.height
    );

    // 2. Animated GIF returns thumbnail without breaking frame count; None when thumb_max_dim = None
    let gif_bytes = make_animated_gif(64, 64);
    let (gif_out, gif_thumb) = zippix_core::compress_bytes_with_thumbnail(
        &gif_bytes,
        Some("anim.gif"),
        &CompressOptions {
            mode: CompressionMode::Strength { value: 5 },
            ..Default::default()
        },
        Some(96),
    )
    .unwrap();
    assert!(gif_thumb.is_some());
    let mut dec = gif::Decoder::new(Cursor::new(&gif_out.bytes)).unwrap();
    let mut count = 0;
    while dec.read_next_frame().unwrap().is_some() {
        count += 1;
    }
    assert_eq!(count, 3);

    let (_, no_thumb) = zippix_core::compress_bytes_with_thumbnail(
        &gif_bytes,
        Some("anim.gif"),
        &CompressOptions {
            mode: CompressionMode::Strength { value: 5 },
            ..Default::default()
        },
        None,
    )
    .unwrap();
    assert!(no_thumb.is_none());

    // 3. Large PNG (> 32 KiB) at strength 0 fast-path returns None; strength 2 returns JPEG thumbnail <= 96px
    let mut noisy = DecodedImage {
        width: 240,
        height: 180,
        rgba: Vec::with_capacity(240 * 180 * 4),
    };
    let mut seed: u32 = 0x51a7_beef;
    for _ in 0..(noisy.width * noisy.height) {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let r = (seed >> 24) as u8;
        let g = (seed >> 16) as u8;
        let b = (seed >> 8) as u8;
        noisy.rgba.extend_from_slice(&[r, g, b, 255]);
    }
    let big_png = encode_raw_png(&noisy);
    assert!(big_png.len() > 32 * 1024);

    let (_, s0_thumb) = zippix_core::compress_bytes_with_thumbnail(
        &big_png,
        Some("big.png"),
        &CompressOptions {
            mode: CompressionMode::Strength { value: 0 },
            ..Default::default()
        },
        Some(96),
    )
    .unwrap();
    assert!(s0_thumb.is_none(), "PNG strength 0 fast path > 32 KiB should skip decoding for thumb");

    let (_, s2_thumb) = zippix_core::compress_bytes_with_thumbnail(
        &big_png,
        Some("big.png"),
        &CompressOptions {
            mode: CompressionMode::Strength { value: 2 },
            ..Default::default()
        },
        Some(96),
    )
    .unwrap();
    let s2_tb = s2_thumb.expect("PNG strength 2 should piggyback JPEG thumbnail");
    assert_eq!(s2_tb.mime, "image/jpeg");
    let (s2_dec, _) = zippix_core::decode_to_rgba(&s2_tb.bytes, Some("t.jpg")).unwrap();
    assert!(s2_dec.width <= 96 && s2_dec.height <= 96);

    // 4. TargetSize fast-skip still returns thumbnail when requested
    let (skip_out, skip_thumb) = zippix_core::compress_bytes_with_thumbnail(
        &big_png,
        Some("big.png"),
        &CompressOptions {
            mode: CompressionMode::TargetSize {
                max_bytes: (big_png.len() as u64) + 1024,
            },
            ..Default::default()
        },
        Some(96),
    )
    .unwrap();
    assert!(skip_out.skipped_no_savings);
    assert!(skip_thumb.is_some());
}

fn make_tiff_with_embedded_jpeg_thumb(orientation: u16, thumb_jpeg: &[u8]) -> Vec<u8> {
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II");
    tiff.extend_from_slice(&42u16.to_le_bytes());
    tiff.extend_from_slice(&8u32.to_le_bytes()); // IFD0 offset

    // IFD0: 1 entry (Orientation 0x0112) + next IFD offset (IFD1)
    tiff.extend_from_slice(&1u16.to_le_bytes());
    tiff.extend_from_slice(&0x0112u16.to_le_bytes());
    tiff.extend_from_slice(&3u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&orientation.to_le_bytes());
    tiff.extend_from_slice(&0u16.to_le_bytes());
    let ifd1_off = (8 + 2 + 12 + 4) as u32;
    tiff.extend_from_slice(&ifd1_off.to_le_bytes());

    // IFD1: 2 entries (JPEGInterchangeFormat=0x0201, Length=0x0202)
    tiff.extend_from_slice(&2u16.to_le_bytes());
    let thumb_data_off = ifd1_off + 2 + 2 * 12 + 4;
    tiff.extend_from_slice(&0x0201u16.to_le_bytes());
    tiff.extend_from_slice(&4u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&thumb_data_off.to_le_bytes());
    tiff.extend_from_slice(&0x0202u16.to_le_bytes());
    tiff.extend_from_slice(&4u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&(thumb_jpeg.len() as u32).to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes()); // next IFD = 0
    tiff.extend_from_slice(thumb_jpeg);
    tiff
}

#[test]
fn jpeg_embedded_exif_thumbnail_extracted_from_prefix_and_oriented() {
    let solid = |w: u32, h: u32, r: u8, g: u8, b: u8| {
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..(w * h) {
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
        DecodedImage { width: w, height: h, rgba }
    };

    let main_blue = solid(1024, 768, 10, 40, 230);
    let thumb_red = solid(64, 48, 230, 20, 20);
    let embedded_jpg = zippix_core::codecs::jpeg::encode(&thumb_red, 80).unwrap();

    // 1. Orientation = 6 on truncated prefix (first 16 KiB)
    let jpg_rot = zippix_core::codecs::jpeg::encode_with_meta(
        &main_blue,
        90,
        &zippix_core::EncodeMetadata {
            exif: Some(make_tiff_with_embedded_jpeg_thumb(6, &embedded_jpg)),
            icc_profile: None,
        },
    )
    .unwrap();
    let prefix_len = jpg_rot.len().min(16 * 1024);
    let extracted_rot =
        zippix_core::make_thumbnail_jpeg_from_exif_prefix(&jpg_rot[..prefix_len], 96)
            .expect("should extract embedded thumbnail from prefix");
    let (dec_rot, _) = zippix_core::decode_to_rgba(&extracted_rot, Some("t.jpg")).unwrap();
    assert!(
        dec_rot.height > dec_rot.width,
        "expected upright thumb, got {}x{}",
        dec_rot.width,
        dec_rot.height
    );
    let center = ((dec_rot.height / 2) * dec_rot.width + (dec_rot.width / 2)) as usize * 4;
    assert!(
        dec_rot.rgba[center] > 180 && dec_rot.rgba[center + 2] < 80,
        "expected red embedded thumb, got {:?}",
        &dec_rot.rgba[center..center + 4]
    );

    // 2. Orientation = 1 fast passthrough returns the raw embedded bytes untouched
    let jpg_normal = zippix_core::codecs::jpeg::encode_with_meta(
        &main_blue,
        90,
        &zippix_core::EncodeMetadata {
            exif: Some(make_tiff_with_embedded_jpeg_thumb(1, &embedded_jpg)),
            icc_profile: None,
        },
    )
    .unwrap();
    let prefix_norm = jpg_normal.len().min(16 * 1024);
    let extracted_norm =
        zippix_core::make_thumbnail_jpeg_from_exif_prefix(&jpg_normal[..prefix_norm], 96)
            .expect("should pass through normal embedded thumbnail");
    assert_eq!(extracted_norm, embedded_jpg);
}

#[test]
fn jpeg_scaled_thumbnail_decode_uses_reduced_idct() {
    let img = make_gradient_rgba(1600, 1200, false);
    let jpg = zippix_core::codecs::jpeg::encode_with_meta(
        &img,
        85,
        &zippix_core::EncodeMetadata {
            exif: Some(make_test_tiff_exif(6, "ScaleCam")),
            icc_profile: None,
        },
    )
    .unwrap();

    let scaled = zippix_core::codecs::jpeg::decode_scaled_for_thumbnail(&jpg, 96).unwrap();
    assert_eq!((scaled.width, scaled.height), (200, 150));

    let thumb = zippix_core::make_thumbnail_jpeg(&jpg, Some("big.jpg"), 96).unwrap();
    let (dec, _) = zippix_core::decode_to_rgba(&thumb, Some("t.jpg")).unwrap();
    assert!(dec.width <= 96 && dec.height <= 96);
    assert!(
        dec.height > dec.width,
        "expected upright scaled thumbnail, got {}x{}",
        dec.width,
        dec.height
    );
}

fn make_apng_bytes(num_frames: u32) -> Vec<u8> {
    let raw = encode_raw_png(&make_gradient_rgba(16, 16, true));
    // Insert an acTL chunk right after IHDR (signature 8 + IHDR 4+4+13+4 = 33 bytes)
    let mut out = Vec::with_capacity(raw.len() + 20);
    out.extend_from_slice(&raw[..33]);
    let mut payload = [0u8; 8];
    payload[0..4].copy_from_slice(&num_frames.to_be_bytes());
    payload[4..8].copy_from_slice(&0u32.to_be_bytes()); // infinite loop
    out.extend_from_slice(&8u32.to_be_bytes());
    out.extend_from_slice(b"acTL");
    out.extend_from_slice(&payload);
    out.extend_from_slice(&0u32.to_be_bytes()); // dummy CRC (ignored by header scanner)
    out.extend_from_slice(&raw[33..]);
    out
}

fn make_ftyp_bytes(major: &[u8; 4], compatible: &[&[u8; 4]]) -> Vec<u8> {
    let box_len = (16 + compatible.len() * 4) as u32;
    let mut out = Vec::with_capacity(box_len as usize);
    out.extend_from_slice(&box_len.to_be_bytes());
    out.extend_from_slice(b"ftyp");
    out.extend_from_slice(major);
    out.extend_from_slice(&0u32.to_be_bytes()); // minor version
    for brand in compatible {
        out.extend_from_slice(*brand);
    }
    out
}

#[test]
fn detect_animation_covers_all_supported_formats() {
    use zippix_core::{detect_animation, AnimationKind};

    // GIF: multi-frame vs single-frame
    let anim_gif = make_animated_gif(16, 16);
    assert_eq!(detect_animation(&anim_gif, ImageFormat::Gif), Some(AnimationKind::Gif));
    let static_gif = zippix_core::codecs::gif::encode_single_frame(
        &make_gradient_rgba(16, 16, false),
        2,
    )
    .unwrap();
    assert_eq!(detect_animation(&static_gif, ImageFormat::Gif), None);

    // WebP: animated (VP8X animation bit + ANIM) vs static
    let mut anim_webp = Vec::new();
    anim_webp.extend_from_slice(b"RIFF");
    anim_webp.extend_from_slice(&34u32.to_le_bytes());
    anim_webp.extend_from_slice(b"WEBP");
    anim_webp.extend_from_slice(b"VP8X");
    anim_webp.extend_from_slice(&10u32.to_le_bytes());
    anim_webp.extend_from_slice(&[0b0000_0010, 0, 0, 0, 15, 0, 0, 15, 0, 0]);
    anim_webp.extend_from_slice(b"ANIM");
    anim_webp.extend_from_slice(&6u32.to_le_bytes());
    anim_webp.extend_from_slice(&[0u8; 6]);
    assert_eq!(detect_animation(&anim_webp, ImageFormat::Webp), Some(AnimationKind::Webp));

    let static_webp = zippix_core::codecs::webp::encode_lossless(
        &make_gradient_rgba(16, 16, false),
    )
    .unwrap();
    assert_eq!(detect_animation(&static_webp, ImageFormat::Webp), None);

    // APNG vs static PNG
    let apng = make_apng_bytes(3);
    assert_eq!(detect_animation(&apng, ImageFormat::Png), Some(AnimationKind::Apng));
    let static_png = encode_raw_png(&make_gradient_rgba(16, 16, true));
    assert_eq!(detect_animation(&static_png, ImageFormat::Png), None);

    // AVIF sequence vs static
    let avis = make_ftyp_bytes(b"avis", &[b"avif"]);
    assert_eq!(detect_animation(&avis, ImageFormat::Avif), Some(AnimationKind::Avif));
    let static_avif = make_ftyp_bytes(b"avif", &[b"mif1"]);
    assert_eq!(detect_animation(&static_avif, ImageFormat::Avif), None);

    // HEIF sequence vs static
    let hevs = make_ftyp_bytes(b"heic", &[b"msf1"]);
    assert_eq!(
        detect_animation(&hevs, ImageFormat::Heic),
        Some(AnimationKind::HeifSequence)
    );
    let static_heic = make_ftyp_bytes(b"heic", &[b"mif1"]);
    assert_eq!(detect_animation(&static_heic, ImageFormat::Heic), None);
}

#[test]
fn apng_kept_unchanged_and_transparent_jpg_emits_notes() {
    let apng = make_apng_bytes(3);

    // 1. Keeping original format without resize preserves exact APNG bytes and emits warning note
    let kept = compress_bytes(&apng, Some("anim.png"), &CompressOptions::default()).unwrap();
    assert!(kept.skipped_no_savings);
    assert_eq!(kept.bytes, apng);
    assert!(
        kept.note
            .as_deref()
            .is_some_and(|n| n.contains("APNG kept unchanged")),
        "unexpected note: {:?}",
        kept.note
    );

    // 2. Converting APNG with alpha to JPG emits BOTH animation loss & transparency notes
    let jpg_from_apng = compress_bytes(
        &apng,
        Some("anim.png"),
        &CompressOptions {
            target_format: TargetFormat::Jpeg,
            ..Default::default()
        },
    )
    .unwrap();
    let note = jpg_from_apng.note.unwrap_or_default();
    assert!(note.contains("APNG first frame converted to JPG"), "note={note}");
    assert!(note.contains("Transparency flattened onto white for JPG"), "note={note}");

    // 3. Static transparent PNG -> JPG emits transparency note
    let raw_alpha_png = encode_raw_png(&make_gradient_rgba(32, 32, true));
    let jpg_from_png = compress_bytes(
        &raw_alpha_png,
        Some("alpha.png"),
        &CompressOptions {
            target_format: TargetFormat::Jpeg,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        jpg_from_png.note.as_deref(),
        Some("Transparency flattened onto white for JPG")
    );
}

#[test]
fn svg_optimizer_does_not_duplicate_xmlns_on_children() {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><g><path d="M0 0L10 10"/></g></svg>"#;
    let out = zippix_core::codecs::svg::optimize_svg(svg, 3).unwrap();
    let text = std::str::from_utf8(&out).unwrap();
    let count = text.matches("xmlns=").count();
    assert_eq!(count, 1, "xmlns should only appear once on root: {text}");
}

#[test]
fn gif_encode_rejects_dimensions_over_u16_max() {
    let oversized = DecodedImage {
        width: 70_000,
        height: 1,
        rgba: vec![0u8; 4],
    };
    let res = zippix_core::codecs::gif::encode_single_frame(&oversized, 2);
    assert!(matches!(res, Err(ZippixError::Encode(_))));
}

#[test]
fn apng_same_size_resize_preserves_animation_and_downscale_warns() {
    let apng = make_apng_bytes(3);

    // Resize configured with identical 16x16 dimensions must keep exact APNG bytes and warn
    let same_size = compress_bytes(
        &apng,
        Some("anim.png"),
        &CompressOptions {
            target_format: TargetFormat::Original,
            resize: ResizeOptions {
                width: Some(16),
                height: Some(16),
                keep_aspect_ratio: true,
                mode: ResizeMode::Contain,
            },
            ..Default::default()
        },
    )
    .unwrap();
    assert!(same_size.skipped_no_savings);
    assert_eq!(same_size.bytes, apng);
    assert!(
        same_size
            .note
            .as_deref()
            .is_some_and(|n| n.contains("APNG kept unchanged")),
        "unexpected note: {:?}",
        same_size.note
    );

    // Actual downscale drops animation and emits resize warning note
    let downscaled = compress_bytes(
        &apng,
        Some("anim.png"),
        &CompressOptions {
            target_format: TargetFormat::Original,
            resize: ResizeOptions {
                width: Some(8),
                height: None,
                keep_aspect_ratio: true,
                mode: ResizeMode::Contain,
            },
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(downscaled.output_width, 8);
    assert!(
        downscaled
            .note
            .as_deref()
            .is_some_and(|n| n.contains("APNG resized to first frame only")),
        "unexpected note: {:?}",
        downscaled.note
    );
}

#[test]
fn gif_decode_first_frame_rejects_oversized_canvas() {
    // Minimal GIF89a header declaring a 20000x20000 canvas (~1.6 GiB > 512 MiB limit)
    let mut bad_gif = Vec::new();
    bad_gif.extend_from_slice(b"GIF89a");
    bad_gif.extend_from_slice(&20_000u16.to_le_bytes());
    bad_gif.extend_from_slice(&20_000u16.to_le_bytes());
    bad_gif.extend_from_slice(&[0x00, 0x00, 0x00]); // packed, bg, aspect
    bad_gif.push(0x3B); // trailer
    let res = zippix_core::codecs::gif::decode_first_frame(&bad_gif);
    assert!(matches!(res, Err(ZippixError::Decode(_))), "got {res:?}");
}
