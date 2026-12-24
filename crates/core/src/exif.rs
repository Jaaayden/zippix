use std::io::Cursor;

use exif::{In, Reader, Tag};

use crate::DecodedImage;

/// Parse the EXIF container once to read Orientation (1..=8, default 1) and
/// optionally extract raw TIFF EXIF bytes with IFD0 Orientation reset in-place to `1`.
pub fn inspect_exif(input: &[u8], need_normalized_bytes: bool) -> (u16, Option<Vec<u8>>) {
    let mut cursor = Cursor::new(input);
    let Ok(exif_data) = Reader::new().read_from_container(&mut cursor) else {
        return (1, None);
    };
    let orientation = exif_data
        .get_field(Tag::Orientation, In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .map(|v| v as u16)
        .unwrap_or(1);

    let normalized = if need_normalized_bytes {
        let slice = exif_data.buf();
        let stripped = slice.strip_prefix(b"Exif\x00\x00").unwrap_or(slice);
        let valid_tiff = stripped.len() >= 8
            && (&stripped[..4] == b"II\x2a\x00" || &stripped[..4] == b"MM\x00\x2a");
        if valid_tiff {
            let mut raw = stripped.to_vec();
            reset_tiff_orientation_to_normal(&mut raw);
            Some(raw)
        } else {
            None
        }
    } else {
        None
    };

    (orientation, normalized)
}

/// Read EXIF Orientation value (1..=8), defaulting to 1 (normal).
pub fn read_orientation(input: &[u8]) -> u16 {
    inspect_exif(input, false).0
}

/// Extract raw TIFF EXIF bytes with IFD0 Orientation reset in-place to `1`
/// so downstream viewers never double-rotate already-oriented pixels.
pub fn extract_normalized_exif(input: &[u8]) -> Option<Vec<u8>> {
    inspect_exif(input, true).1
}

/// Extract embedded EXIF IFD1 JPEG thumbnail bytes and effective orientation (1..=8).
/// Safe to call on a truncated JPEG prefix (e.g., first 128 KiB).
pub fn extract_embedded_jpeg_thumbnail(input: &[u8]) -> Option<(Vec<u8>, u16)> {
    let mut cursor = Cursor::new(input);
    let exif_data = Reader::new().read_from_container(&mut cursor).ok()?;
    let offset = exif_data
        .get_field(Tag::JPEGInterchangeFormat, In::THUMBNAIL)?
        .value
        .get_uint(0)? as usize;
    let len = exif_data
        .get_field(Tag::JPEGInterchangeFormatLength, In::THUMBNAIL)?
        .value
        .get_uint(0)? as usize;
    if !(128..=256 * 1024).contains(&len) {
        return None;
    }
    let end = offset.checked_add(len)?;
    let slice = exif_data.buf().get(offset..end)?;
    if !slice.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let orientation = exif_data
        .get_field(Tag::Orientation, In::THUMBNAIL)
        .and_then(|f| f.value.get_uint(0))
        .or_else(|| {
            exif_data
                .get_field(Tag::Orientation, In::PRIMARY)
                .and_then(|f| f.value.get_uint(0))
        })
        .map(|v| v as u16)
        .unwrap_or(1);
    Some((slice.to_vec(), orientation))
}

/// Reset IFD0 Orientation tag (0x0112) in-place to 1 without changing any byte offsets.
pub fn reset_tiff_orientation_to_normal(tiff: &mut [u8]) {
    if tiff.len() < 8 {
        return;
    }
    let little_endian = match &tiff[..4] {
        b"II\x2a\x00" => true,
        b"MM\x00\x2a" => false,
        _ => return,
    };

    let read_u16 = |buf: &[u8], off: usize| -> Option<u16> {
        let bytes = buf.get(off..off + 2)?;
        let arr: [u8; 2] = bytes.try_into().ok()?;
        Some(if little_endian {
            u16::from_le_bytes(arr)
        } else {
            u16::from_be_bytes(arr)
        })
    };
    let read_u32 = |buf: &[u8], off: usize| -> Option<u32> {
        let bytes = buf.get(off..off + 4)?;
        let arr: [u8; 4] = bytes.try_into().ok()?;
        Some(if little_endian {
            u32::from_le_bytes(arr)
        } else {
            u32::from_be_bytes(arr)
        })
    };

    let Some(ifd0_off) = read_u32(tiff, 4).map(|v| v as usize) else {
        return;
    };
    let Some(entry_count) = read_u16(tiff, ifd0_off).map(|v| v as usize) else {
        return;
    };

    let entries_start = match ifd0_off.checked_add(2) {
        Some(v) => v,
        None => return,
    };

    for idx in 0..entry_count {
        let Some(entry_off) = idx.checked_mul(12).and_then(|d| entries_start.checked_add(d)) else {
            break;
        };
        if entry_off + 12 > tiff.len() {
            break;
        }
        let Some(tag) = read_u16(tiff, entry_off) else {
            break;
        };
        if tag != 0x0112 {
            continue;
        }
        let Some(field_type) = read_u16(tiff, entry_off + 2) else {
            break;
        };
        let Some(count) = read_u32(tiff, entry_off + 4) else {
            break;
        };
        if count != 1 {
            continue;
        }
        match field_type {
            3 => {
                // SHORT (u16), inline in the first 2 bytes of value/offset field
                let bytes = if little_endian {
                    1u16.to_le_bytes()
                } else {
                    1u16.to_be_bytes()
                };
                tiff[entry_off + 8..entry_off + 10].copy_from_slice(&bytes);
            }
            4 => {
                // LONG (u32), inline in the 4-byte value/offset field
                let bytes = if little_endian {
                    1u32.to_le_bytes()
                } else {
                    1u32.to_be_bytes()
                };
                tiff[entry_off + 8..entry_off + 12].copy_from_slice(&bytes);
            }
            _ => {}
        }
    }
}

/// Apply EXIF orientation transformation directly on straight RGBA8 pixels.
pub fn apply_orientation(img: DecodedImage, orientation: u16) -> DecodedImage {
    let w = img.width as usize;
    let h = img.height as usize;
    let src = img.rgba;

    match orientation {
        2 => {
            // Flip horizontal
            let mut dst = vec![0u8; src.len()];
            for y in 0..h {
                for x in 0..w {
                    let s = (y * w + x) * 4;
                    let d = (y * w + (w - 1 - x)) * 4;
                    dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
                }
            }
            DecodedImage {
                width: img.width,
                height: img.height,
                rgba: dst,
            }
        }
        3 => {
            // Rotate 180
            let mut dst = vec![0u8; src.len()];
            for y in 0..h {
                for x in 0..w {
                    let s = (y * w + x) * 4;
                    let d = ((h - 1 - y) * w + (w - 1 - x)) * 4;
                    dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
                }
            }
            DecodedImage {
                width: img.width,
                height: img.height,
                rgba: dst,
            }
        }
        4 => {
            // Flip vertical
            let mut dst = vec![0u8; src.len()];
            for y in 0..h {
                let s_row = y * w * 4;
                let d_row = (h - 1 - y) * w * 4;
                dst[d_row..d_row + w * 4].copy_from_slice(&src[s_row..s_row + w * 4]);
            }
            DecodedImage {
                width: img.width,
                height: img.height,
                rgba: dst,
            }
        }
        5 => {
            // Transpose (rotate 90 CW + flip H)
            let nw = h;
            let mut dst = vec![0u8; src.len()];
            for y in 0..h {
                for x in 0..w {
                    let s = (y * w + x) * 4;
                    let d = (x * nw + y) * 4;
                    dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
                }
            }
            DecodedImage {
                width: img.height,
                height: img.width,
                rgba: dst,
            }
        }
        6 => {
            // Rotate 90 CW
            let nw = h;
            let mut dst = vec![0u8; src.len()];
            for y in 0..h {
                for x in 0..w {
                    let s = (y * w + x) * 4;
                    let d = (x * nw + (h - 1 - y)) * 4;
                    dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
                }
            }
            DecodedImage {
                width: img.height,
                height: img.width,
                rgba: dst,
            }
        }
        7 => {
            // Transverse (rotate 270 CW + flip H)
            let nw = h;
            let mut dst = vec![0u8; src.len()];
            for y in 0..h {
                for x in 0..w {
                    let s = (y * w + x) * 4;
                    let d = ((w - 1 - x) * nw + (h - 1 - y)) * 4;
                    dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
                }
            }
            DecodedImage {
                width: img.height,
                height: img.width,
                rgba: dst,
            }
        }
        8 => {
            // Rotate 270 CW
            let nw = h;
            let mut dst = vec![0u8; src.len()];
            for y in 0..h {
                for x in 0..w {
                    let s = (y * w + x) * 4;
                    let d = ((w - 1 - x) * nw + y) * 4;
                    dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
                }
            }
            DecodedImage {
                width: img.height,
                height: img.width,
                rgba: dst,
            }
        }
        _ => DecodedImage {
            width: img.width,
            height: img.height,
            rgba: src,
        },
    }
}
