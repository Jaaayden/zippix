use std::io::Cursor;

use crate::{detect_format, ImageFormat};

/// Optional metadata carried from decoder to encoder.
///
/// `exif` contains raw TIFF bytes (without JPEG's `Exif\0\0` prefix) with IFD0
/// Orientation already normalized to `1`.
/// `icc_profile` contains raw ICC profile bytes matching the decoded pixel color space.
#[derive(Debug, Clone, Default)]
pub struct EncodeMetadata {
    pub exif: Option<Vec<u8>>,
    pub icc_profile: Option<Vec<u8>>,
}

impl EncodeMetadata {
    pub fn is_empty(&self) -> bool {
        self.exif.as_ref().is_none_or(Vec::is_empty)
            && self.icc_profile.as_ref().is_none_or(Vec::is_empty)
    }
}

/// Extract ICC profile bytes from an encoded image container without full pixel decode.
/// Useful for WASM workers that re-inject metadata after external lossy WebP encoding.
pub fn extract_icc_profile(input: &[u8], file_name_hint: Option<&str>) -> Option<Vec<u8>> {
    match detect_format(input, file_name_hint)? {
        ImageFormat::Jpeg => {
            let mut dec = zune_jpeg::JpegDecoder::new(Cursor::new(input));
            let _ = dec.decode_headers();
            dec.icc_profile().filter(|b| !b.is_empty())
        }
        ImageFormat::Png => {
            let dec = png::Decoder::new(Cursor::new(input));
            let reader = dec.read_info().ok()?;
            reader
                .info()
                .icc_profile
                .as_deref()
                .filter(|b| !b.is_empty())
                .map(|b| b.to_vec())
        }
        ImageFormat::Webp => {
            let mut dec = image_webp::WebPDecoder::new(Cursor::new(input)).ok()?;
            dec.icc_profile().ok().flatten().filter(|b| !b.is_empty())
        }
        ImageFormat::Avif | ImageFormat::Heic => extract_isobmff_icc(input),
        ImageFormat::Gif | ImageFormat::Svg => None,
    }
}

/// Scan ISOBMFF `meta` -> `iprp` -> `ipco` -> `colr` boxes for `prof` / `rICC` profiles.
pub fn extract_isobmff_icc(input: &[u8]) -> Option<Vec<u8>> {
    scan_isobmff_boxes(input, 0)
}

fn scan_isobmff_boxes(data: &[u8], depth: u8) -> Option<Vec<u8>> {
    if depth > 6 {
        return None;
    }
    let mut off = 0usize;
    while off + 8 <= data.len() {
        let size32 = u32::from_be_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]);
        let box_type = &data[off + 4..off + 8];
        let (header_len, box_len) = if size32 == 1 {
            if off + 16 > data.len() {
                break;
            }
            let size64 = u64::from_be_bytes([
                data[off + 8],
                data[off + 9],
                data[off + 10],
                data[off + 11],
                data[off + 12],
                data[off + 13],
                data[off + 14],
                data[off + 15],
            ]);
            let len = usize::try_from(size64).ok()?;
            (16usize, len)
        } else if size32 == 0 {
            (8usize, data.len() - off)
        } else {
            (8usize, size32 as usize)
        };

        if box_len < header_len {
            break;
        }
        let end = off.checked_add(box_len)?;
        if end > data.len() {
            break;
        }
        let payload = &data[off + header_len..end];

        match box_type {
            b"colr" => {
                if payload.len() > 4 && (&payload[..4] == b"prof" || &payload[..4] == b"rICC") {
                    let icc = &payload[4..];
                    if !icc.is_empty() {
                        return Some(icc.to_vec());
                    }
                }
            }
            b"meta" => {
                // FullBox header is 4 bytes (version + flags)
                if payload.len() > 4 {
                    if let Some(found) = scan_isobmff_boxes(&payload[4..], depth + 1) {
                        return Some(found);
                    }
                }
            }
            b"iprp" | b"ipco" => {
                if let Some(found) = scan_isobmff_boxes(payload, depth + 1) {
                    return Some(found);
                }
            }
            _ => {}
        }

        off = end;
    }
    None
}
