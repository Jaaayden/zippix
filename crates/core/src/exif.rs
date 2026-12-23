use std::io::Cursor;

use exif::{In, Reader, Tag};

use crate::DecodedImage;

/// Read EXIF Orientation value (1..=8), defaulting to 1 (normal).
pub fn read_orientation(input: &[u8]) -> u16 {
    let mut cursor = Cursor::new(input);
    let Ok(exif_data) = Reader::new().read_from_container(&mut cursor) else {
        return 1;
    };
    exif_data
        .get_field(Tag::Orientation, In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .map(|v| v as u16)
        .unwrap_or(1)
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
