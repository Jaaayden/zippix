use ravif::{Encoder, Img};
use rgb::FromSlice;

use crate::metadata::EncodeMetadata;
use crate::{DecodedImage, ZippixError};

#[cfg(feature = "native-avif-decode")]
pub fn decode(input: &[u8]) -> Result<DecodedImage, ZippixError> {
    let decoder = avif_decode::Decoder::from_avif(input)
        .map_err(|e| ZippixError::Decode(format!("AVIF parse failed: {e}")))?;
    let image = decoder
        .to_image()
        .map_err(|e| ZippixError::Decode(format!("AVIF decode failed: {e}")))?;

    let (width, height, rgba) = match image {
        avif_decode::Image::Rgb8(img) => {
            let (w, h) = (img.width() as u32, img.height() as u32);
            let mut out = Vec::with_capacity(w as usize * h as usize * 4);
            for p in img.buf() {
                out.extend_from_slice(&[p.r, p.g, p.b, 255]);
            }
            (w, h, out)
        }
        avif_decode::Image::Rgba8(img) => {
            let (w, h) = (img.width() as u32, img.height() as u32);
            let mut out = Vec::with_capacity(w as usize * h as usize * 4);
            for p in img.buf() {
                out.extend_from_slice(&[p.r, p.g, p.b, p.a]);
            }
            (w, h, out)
        }
        avif_decode::Image::Rgb16(img) => {
            let (w, h) = (img.width() as u32, img.height() as u32);
            let mut out = Vec::with_capacity(w as usize * h as usize * 4);
            for p in img.buf() {
                out.extend_from_slice(&[(p.r >> 8) as u8, (p.g >> 8) as u8, (p.b >> 8) as u8, 255]);
            }
            (w, h, out)
        }
        avif_decode::Image::Rgba16(img) => {
            let (w, h) = (img.width() as u32, img.height() as u32);
            let mut out = Vec::with_capacity(w as usize * h as usize * 4);
            for p in img.buf() {
                out.extend_from_slice(&[
                    (p.r >> 8) as u8,
                    (p.g >> 8) as u8,
                    (p.b >> 8) as u8,
                    (p.a >> 8) as u8,
                ]);
            }
            (w, h, out)
        }
        avif_decode::Image::Gray8(img) => {
            let (w, h) = (img.width() as u32, img.height() as u32);
            let mut out = Vec::with_capacity(w as usize * h as usize * 4);
            for p in img.buf() {
                let g = p.value();
                out.extend_from_slice(&[g, g, g, 255]);
            }
            (w, h, out)
        }
        avif_decode::Image::Gray16(img) => {
            let (w, h) = (img.width() as u32, img.height() as u32);
            let mut out = Vec::with_capacity(w as usize * h as usize * 4);
            for p in img.buf() {
                let g = (p.value() >> 8) as u8;
                out.extend_from_slice(&[g, g, g, 255]);
            }
            (w, h, out)
        }
    };

    Ok(DecodedImage {
        width,
        height,
        rgba,
    })
}

#[cfg(not(feature = "native-avif-decode"))]
pub fn decode(_input: &[u8]) -> Result<DecodedImage, ZippixError> {
    Err(ZippixError::PlatformUnsupported(
        "native AVIF decoding".into(),
    ))
}

pub fn encode(img: &DecodedImage, quality: f32, speed: u8) -> Result<Vec<u8>, ZippixError> {
    encode_with_meta(img, quality, speed, &EncodeMetadata::default())
}

pub fn encode_with_meta(
    img: &DecodedImage,
    quality: f32,
    speed: u8,
    meta: &EncodeMetadata,
) -> Result<Vec<u8>, ZippixError> {
    let buf = Img::new(img.rgba.as_rgba(), img.width as usize, img.height as usize);
    let mut enc = Encoder::new()
        .with_quality(quality.clamp(1.0, 100.0))
        .with_alpha_quality(quality.clamp(1.0, 100.0))
        .with_speed(speed.clamp(1, 10));
    if let Some(exif) = meta.exif.as_deref().filter(|b| !b.is_empty()) {
        enc = enc.with_exif(exif);
    }
    let res = enc
        .encode_rgba(buf)
        .map_err(|e| ZippixError::Encode(format!("AVIF encode failed: {e}")))?;
    Ok(res.avif_file)
}
