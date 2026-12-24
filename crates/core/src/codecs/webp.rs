use std::io::Cursor;

use image_webp::WebPDecoder;
#[cfg(not(feature = "native-webp"))]
use image_webp::{ColorType as WebpColor, WebPEncoder};

use crate::metadata::EncodeMetadata;
use crate::{DecodedImage, ZippixError};

/// WebP bitstream stores width and height in 14 bits (max 16383 px per side).
pub const WEBP_MAX_DIM: u32 = 16_383;

fn check_webp_dims(width: u32, height: u32) -> Result<(), ZippixError> {
    if width > WEBP_MAX_DIM || height > WEBP_MAX_DIM {
        return Err(ZippixError::Encode(format!(
            "WebP format limits max dimensions to {WEBP_MAX_DIM} px (got {width}x{height}); resize the image or choose JPG / PNG / AVIF"
        )));
    }
    Ok(())
}

pub fn decode(input: &[u8]) -> Result<DecodedImage, ZippixError> {
    Ok(decode_with_icc(input)?.0)
}

pub fn decode_with_icc(input: &[u8]) -> Result<(DecodedImage, Option<Vec<u8>>), ZippixError> {
    let mut decoder = WebPDecoder::new(Cursor::new(input))
        .map_err(|e| ZippixError::Decode(format!("WebP decoder init failed: {e}")))?;
    let icc = decoder.icc_profile().ok().flatten().filter(|b| !b.is_empty());
    let (width, height) = decoder.dimensions();
    let has_alpha = decoder.has_alpha();
    let mut raw = vec![
        0u8;
        decoder
            .output_buffer_size()
            .ok_or_else(|| ZippixError::Decode("WebP image dimensions too large".into()))?
    ];
    decoder
        .read_image(&mut raw)
        .map_err(|e| ZippixError::Decode(format!("WebP decode failed: {e}")))?;
    let rgba = if has_alpha {
        raw
    } else {
        let mut out = Vec::with_capacity((width as usize) * (height as usize) * 4);
        for p in raw.as_chunks::<3>().0 {
            out.extend_from_slice(&[p[0], p[1], p[2], 255]);
        }
        out
    };
    Ok((
        DecodedImage {
            width,
            height,
            rgba,
        },
        icc,
    ))
}

/// Inject ICC (`ICCP`) and/or EXIF (`EXIF`) chunks into a single-frame WebP RIFF container,
/// upgrading simple `VP8 `/`VP8L` containers to extended `VP8X` when needed.
pub fn inject_metadata(
    webp_bytes: &[u8],
    width: u32,
    height: u32,
    has_alpha_hint: bool,
    meta: &EncodeMetadata,
) -> Vec<u8> {
    if meta.is_empty()
        || width == 0
        || height == 0
        || webp_bytes.len() < 12
        || &webp_bytes[..4] != b"RIFF"
        || &webp_bytes[8..12] != b"WEBP"
    {
        return webp_bytes.to_vec();
    }

    let mut off = 12usize;
    let mut alph: Option<&[u8]> = None;
    let mut image_chunk: Option<([u8; 4], &[u8])> = None;
    let mut vp8x_alpha = false;
    let mut is_animated = false;

    while off + 8 <= webp_bytes.len() {
        let fourcc: [u8; 4] = [
            webp_bytes[off],
            webp_bytes[off + 1],
            webp_bytes[off + 2],
            webp_bytes[off + 3],
        ];
        let len = u32::from_le_bytes([
            webp_bytes[off + 4],
            webp_bytes[off + 5],
            webp_bytes[off + 6],
            webp_bytes[off + 7],
        ]) as usize;
        let payload_start = off + 8;
        let Some(payload_end) = payload_start.checked_add(len) else {
            return webp_bytes.to_vec();
        };
        if payload_end > webp_bytes.len() {
            return webp_bytes.to_vec();
        }
        let payload = &webp_bytes[payload_start..payload_end];

        match &fourcc {
            b"VP8X" => {
                if let Some(&flags) = payload.first() {
                    vp8x_alpha = (flags & (1 << 4)) != 0;
                    if (flags & (1 << 1)) != 0 {
                        is_animated = true;
                    }
                }
            }
            b"ANIM" | b"ANMF" => {
                is_animated = true;
            }
            b"ALPH" => {
                alph = Some(payload);
            }
            b"VP8 " | b"VP8L" => {
                image_chunk = Some((fourcc, payload));
            }
            _ => {}
        }

        let padded = len.saturating_add(len & 1);
        let Some(next) = payload_start.checked_add(padded) else {
            break;
        };
        off = next;
    }

    if is_animated {
        return webp_bytes.to_vec();
    }
    let Some((img_fourcc, img_payload)) = image_chunk else {
        return webp_bytes.to_vec();
    };

    let icc = meta.icc_profile.as_deref().filter(|b| !b.is_empty());
    let exif = meta.exif.as_deref().filter(|b| !b.is_empty());
    if icc.is_none() && exif.is_none() {
        return webp_bytes.to_vec();
    }

    let has_alpha = alph.is_some() || vp8x_alpha || has_alpha_hint;
    let mut flags = 0u8;
    if icc.is_some() {
        flags |= 1 << 5;
    }
    if has_alpha {
        flags |= 1 << 4;
    }
    if exif.is_some() {
        flags |= 1 << 3;
    }

    let cw = (width - 1).to_le_bytes();
    let ch = (height - 1).to_le_bytes();
    let vp8x = [flags, 0, 0, 0, cw[0], cw[1], cw[2], ch[0], ch[1], ch[2]];

    let chunk_total = |n: usize| 8 + n + (n & 1);
    let mut out_len = 12 + chunk_total(vp8x.len()) + chunk_total(img_payload.len());
    if let Some(b) = icc {
        out_len += chunk_total(b.len());
    }
    if let Some(b) = alph {
        out_len += chunk_total(b.len());
    }
    if let Some(b) = exif {
        out_len += chunk_total(b.len());
    }

    let mut out = Vec::with_capacity(out_len);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((out_len - 8) as u32).to_le_bytes());
    out.extend_from_slice(b"WEBP");

    fn push_chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
        out.extend_from_slice(tag);
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(payload);
        if payload.len() & 1 == 1 {
            out.push(0);
        }
    }

    push_chunk(&mut out, b"VP8X", &vp8x);
    if let Some(b) = icc {
        push_chunk(&mut out, b"ICCP", b);
    }
    if let Some(b) = alph {
        push_chunk(&mut out, b"ALPH", b);
    }
    push_chunk(&mut out, &img_fourcc, img_payload);
    if let Some(b) = exif {
        push_chunk(&mut out, b"EXIF", b);
    }

    out
}

#[cfg(feature = "native-webp")]
pub fn encode_lossless(img: &DecodedImage) -> Result<Vec<u8>, ZippixError> {
    encode_lossless_with_meta(img, &EncodeMetadata::default())
}

#[cfg(feature = "native-webp")]
pub fn encode_lossless_with_meta(
    img: &DecodedImage,
    meta: &EncodeMetadata,
) -> Result<Vec<u8>, ZippixError> {
    check_webp_dims(img.width, img.height)?;
    let encoder = webp::Encoder::from_rgba(&img.rgba, img.width, img.height);
    let mem = encoder
        .encode_simple(true, 75.0)
        .map_err(|e| ZippixError::Encode(format!("WebP lossless encode failed: {e:?}")))?;
    if meta.is_empty() {
        return Ok(mem.to_vec());
    }
    Ok(inject_metadata(
        &mem,
        img.width,
        img.height,
        img.has_transparency(),
        meta,
    ))
}

#[cfg(not(feature = "native-webp"))]
pub fn encode_lossless(img: &DecodedImage) -> Result<Vec<u8>, ZippixError> {
    encode_lossless_with_meta(img, &EncodeMetadata::default())
}

#[cfg(not(feature = "native-webp"))]
pub fn encode_lossless_with_meta(
    img: &DecodedImage,
    meta: &EncodeMetadata,
) -> Result<Vec<u8>, ZippixError> {
    check_webp_dims(img.width, img.height)?;
    let mut out = Vec::new();
    let has_alpha = img.has_transparency();
    let mut encoder = WebPEncoder::new(&mut out);
    if let Some(icc) = meta.icc_profile.as_ref().filter(|b| !b.is_empty()) {
        encoder.set_icc_profile(icc.clone());
    }
    if let Some(exif) = meta.exif.as_ref().filter(|b| !b.is_empty()) {
        encoder.set_exif_metadata(exif.clone());
    }
    if has_alpha {
        encoder
            .encode(&img.rgba, img.width, img.height, WebpColor::Rgba8)
            .map_err(|e| ZippixError::Encode(format!("WebP lossless encode failed: {e}")))?;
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
            .map_err(|e| ZippixError::Encode(format!("WebP lossless encode failed: {e}")))?;
    }
    Ok(out)
}

#[cfg(feature = "native-webp")]
pub fn encode_lossy(img: &DecodedImage, quality: u8) -> Result<Vec<u8>, ZippixError> {
    encode_lossy_with_meta(img, quality, &EncodeMetadata::default())
}

#[cfg(feature = "native-webp")]
pub fn encode_lossy_with_meta(
    img: &DecodedImage,
    quality: u8,
    meta: &EncodeMetadata,
) -> Result<Vec<u8>, ZippixError> {
    check_webp_dims(img.width, img.height)?;
    let encoder = webp::Encoder::from_rgba(&img.rgba, img.width, img.height);
    let mem = encoder
        .encode_simple(false, quality.clamp(5, 100) as f32)
        .map_err(|e| ZippixError::Encode(format!("WebP encode failed: {e:?}")))?;
    if meta.is_empty() {
        return Ok(mem.to_vec());
    }
    Ok(inject_metadata(
        &mem,
        img.width,
        img.height,
        img.has_transparency(),
        meta,
    ))
}

#[cfg(not(feature = "native-webp"))]
pub fn encode_lossy(img: &DecodedImage, quality: u8) -> Result<Vec<u8>, ZippixError> {
    encode_lossy_with_meta(img, quality, &EncodeMetadata::default())
}

#[cfg(not(feature = "native-webp"))]
pub fn encode_lossy_with_meta(
    img: &DecodedImage,
    _quality: u8,
    meta: &EncodeMetadata,
) -> Result<Vec<u8>, ZippixError> {
    check_webp_dims(img.width, img.height)?;
    // WASM builds route lossy WebP encoding through @jsquash/webp in the Web Worker.
    // Fallback to lossless pure-Rust WebP when called directly.
    encode_lossless_with_meta(img, meta)
}
