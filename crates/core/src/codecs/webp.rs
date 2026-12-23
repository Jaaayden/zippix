use std::io::Cursor;

use image_webp::WebPDecoder;
#[cfg(not(feature = "native-webp"))]
use image_webp::{ColorType as WebpColor, WebPEncoder};

use crate::{DecodedImage, ZippixError};

/// WebP bitstream stores width and height in 14 bits (max 16383 px per side).
pub const WEBP_MAX_DIM: u32 = 16_383;

fn check_webp_dims(width: u32, height: u32) -> Result<(), ZippixError> {
    if width > WEBP_MAX_DIM || height > WEBP_MAX_DIM {
        return Err(ZippixError::Encode(format!(
            "WebP 格式规范限制最大宽高为 {WEBP_MAX_DIM} px（当前 {width}×{height}），请设置缩放尺寸或改选 JPG / PNG / AVIF"
        )));
    }
    Ok(())
}

pub fn decode(input: &[u8]) -> Result<DecodedImage, ZippixError> {
    let mut decoder = WebPDecoder::new(Cursor::new(input))
        .map_err(|e| ZippixError::Decode(format!("WebP 解码初始化失败：{e}")))?;
    let (width, height) = decoder.dimensions();
    let has_alpha = decoder.has_alpha();
    let mut raw = vec![0u8; decoder.output_buffer_size().ok_or_else(|| {
        ZippixError::Decode("WebP 图像尺寸过大".into())
    })?];
    decoder
        .read_image(&mut raw)
        .map_err(|e| ZippixError::Decode(format!("WebP 解码失败：{e}")))?;
    let rgba = if has_alpha {
        raw
    } else {
        raw.as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect()
    };
    Ok(DecodedImage {
        width,
        height,
        rgba,
    })
}

#[cfg(feature = "native-webp")]
pub fn encode_lossless(img: &DecodedImage) -> Result<Vec<u8>, ZippixError> {
    check_webp_dims(img.width, img.height)?;
    let encoder = webp::Encoder::from_rgba(&img.rgba, img.width, img.height);
    let mem = encoder
        .encode_simple(true, 75.0)
        .map_err(|e| ZippixError::Encode(format!("WebP 无损编码失败：{e:?}")))?;
    Ok(mem.to_vec())
}

#[cfg(not(feature = "native-webp"))]
pub fn encode_lossless(img: &DecodedImage) -> Result<Vec<u8>, ZippixError> {
    check_webp_dims(img.width, img.height)?;
    let mut out = Vec::new();
    let has_alpha = img.has_transparency();
    let encoder = WebPEncoder::new(&mut out);
    if has_alpha {
        encoder
            .encode(&img.rgba, img.width, img.height, WebpColor::Rgba8)
            .map_err(|e| ZippixError::Encode(format!("WebP 无损编码失败：{e}")))?;
    } else {
        let rgb: Vec<u8> = img
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect();
        encoder
            .encode(&rgb, img.width, img.height, WebpColor::Rgb8)
            .map_err(|e| ZippixError::Encode(format!("WebP 无损编码失败：{e}")))?;
    }
    Ok(out)
}

#[cfg(feature = "native-webp")]
pub fn encode_lossy(img: &DecodedImage, quality: u8) -> Result<Vec<u8>, ZippixError> {
    check_webp_dims(img.width, img.height)?;
    let encoder = webp::Encoder::from_rgba(&img.rgba, img.width, img.height);
    let mem = encoder
        .encode_simple(false, quality.clamp(5, 100) as f32)
        .map_err(|e| ZippixError::Encode(format!("WebP 编码失败：{e:?}")))?;
    Ok(mem.to_vec())
}

#[cfg(not(feature = "native-webp"))]
pub fn encode_lossy(img: &DecodedImage, _quality: u8) -> Result<Vec<u8>, ZippixError> {
    check_webp_dims(img.width, img.height)?;
    // WASM builds route lossy WebP encoding through @jsquash/webp in the Web Worker.
    // Fallback to lossless pure-Rust WebP when called directly.
    encode_lossless(img)
}
