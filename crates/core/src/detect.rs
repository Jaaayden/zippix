use std::io::{self, Read};

use serde::{Deserialize, Serialize};

use crate::ImageFormat;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AnimationKind {
    Gif,
    Webp,
    Apng,
    Avif,
    HeifSequence,
}

impl AnimationKind {
    pub fn display_label(self) -> &'static str {
        match self {
            AnimationKind::Gif => "GIF",
            AnimationKind::Webp => "Animated WebP",
            AnimationKind::Apng => "APNG",
            AnimationKind::Avif => "Animated AVIF",
            AnimationKind::HeifSequence => "Animated HEIF",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            AnimationKind::Gif => "gif",
            AnimationKind::Webp => "webp",
            AnimationKind::Apng => "apng",
            AnimationKind::Avif => "avif",
            AnimationKind::HeifSequence => "heifSequence",
        }
    }
}

/// Detect whether an image byte slice contains animation / image sequence data.
pub fn detect_animation(input: &[u8], format: ImageFormat) -> Option<AnimationKind> {
    match format {
        ImageFormat::Gif => {
            let mut cursor = io::Cursor::new(input);
            if is_gif_animated_reader(&mut cursor) {
                Some(AnimationKind::Gif)
            } else {
                None
            }
        }
        ImageFormat::Webp => {
            if is_webp_animated(input) {
                Some(AnimationKind::Webp)
            } else {
                None
            }
        }
        ImageFormat::Png => {
            if is_png_animated(input) {
                Some(AnimationKind::Apng)
            } else {
                None
            }
        }
        ImageFormat::Avif => {
            if is_avif_animated(input) {
                Some(AnimationKind::Avif)
            } else {
                None
            }
        }
        ImageFormat::Heic => {
            if is_heif_sequence(input) {
                Some(AnimationKind::HeifSequence)
            } else {
                None
            }
        }
        ImageFormat::Jpeg | ImageFormat::Svg => None,
    }
}

fn read_exact_or_false<R: Read>(reader: &mut R, buf: &mut [u8]) -> bool {
    reader.read_exact(buf).is_ok()
}

fn skip_bytes<R: Read>(reader: &mut R, mut remaining: u64) -> bool {
    let mut scratch = [0u8; 4096];
    while remaining > 0 {
        let to_read = remaining.min(scratch.len() as u64) as usize;
        match reader.read(&mut scratch[..to_read]) {
            Ok(0) => return false,
            Ok(n) => remaining -= n as u64,
            Err(_) => return false,
        }
    }
    true
}

fn skip_gif_sub_blocks<R: Read>(reader: &mut R) -> bool {
    let mut len_buf = [0u8; 1];
    loop {
        if !read_exact_or_false(reader, &mut len_buf) {
            return false;
        }
        let block_len = len_buf[0] as u64;
        if block_len == 0 {
            return true;
        }
        if !skip_bytes(reader, block_len) {
            return false;
        }
    }
}

/// Lightweight streaming GIF block scanner that stops as soon as the 2nd image
/// frame descriptor is encountered, without performing LZW decompression.
pub fn is_gif_animated_reader<R: Read>(reader: &mut R) -> bool {
    let mut header = [0u8; 6];
    if !read_exact_or_false(reader, &mut header) {
        return false;
    }
    if &header != b"GIF87a" && &header != b"GIF89a" {
        return false;
    }
    let mut lsd = [0u8; 7];
    if !read_exact_or_false(reader, &mut lsd) {
        return false;
    }
    let packed = lsd[4];
    if (packed & 0x80) != 0 {
        let gct_entries = 1u64 << ((packed & 0x07) + 1);
        if !skip_bytes(reader, gct_entries * 3) {
            return false;
        }
    }

    let mut frame_count = 0usize;
    let mut tag = [0u8; 1];
    loop {
        if !read_exact_or_false(reader, &mut tag) {
            break;
        }
        match tag[0] {
            0x2C => {
                frame_count += 1;
                if frame_count >= 2 {
                    return true;
                }
                // Image Descriptor: left(2), top(2), width(2), height(2), packed(1)
                let mut desc = [0u8; 9];
                if !read_exact_or_false(reader, &mut desc) {
                    return false;
                }
                let img_packed = desc[8];
                if (img_packed & 0x80) != 0 {
                    let lct_entries = 1u64 << ((img_packed & 0x07) + 1);
                    if !skip_bytes(reader, lct_entries * 3) {
                        return false;
                    }
                }
                // LZW minimum code size byte
                let mut min_code = [0u8; 1];
                if !read_exact_or_false(reader, &mut min_code) {
                    return false;
                }
                if !skip_gif_sub_blocks(reader) {
                    return false;
                }
            }
            0x21 => {
                // Extension introducer: skip label byte + sub-blocks
                let mut label = [0u8; 1];
                if !read_exact_or_false(reader, &mut label) {
                    return false;
                }
                if !skip_gif_sub_blocks(reader) {
                    return false;
                }
            }
            0x3B => {
                // Trailer
                break;
            }
            _ => {
                // Unexpected byte / truncated stream
                break;
            }
        }
    }

    false
}

fn is_webp_animated(data: &[u8]) -> bool {
    if data.len() < 12 || &data[..4] != b"RIFF" || &data[8..12] != b"WEBP" {
        return false;
    }
    let mut off = 12usize;
    while off + 8 <= data.len() {
        let fourcc = &data[off..off + 4];
        let len = u32::from_le_bytes([
            data[off + 4],
            data[off + 5],
            data[off + 6],
            data[off + 7],
        ]) as usize;
        let payload_start = off + 8;
        if fourcc == b"VP8X" && payload_start < data.len() && (data[payload_start] & (1 << 1)) != 0
        {
            return true;
        }
        if fourcc == b"ANIM" || fourcc == b"ANMF" {
            return true;
        }
        let padded = len.saturating_add(len & 1);
        let Some(next) = payload_start.checked_add(padded) else {
            break;
        };
        if next <= off {
            break;
        }
        off = next;
    }
    false
}

fn is_png_animated(data: &[u8]) -> bool {
    if data.len() < 8 || data[..8] != [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        return false;
    }
    let mut off = 8usize;
    while off + 8 <= data.len() {
        let len = u32::from_be_bytes([
            data[off],
            data[off + 1],
            data[off + 2],
            data[off + 3],
        ]) as usize;
        let chunk_type = &data[off + 4..off + 8];
        let payload_start = off + 8;
        if chunk_type == b"acTL" && len == 8 {
            if let Some(end) = payload_start.checked_add(4) {
                if end <= data.len() {
                    let num_frames = u32::from_be_bytes([
                        data[payload_start],
                        data[payload_start + 1],
                        data[payload_start + 2],
                        data[payload_start + 3],
                    ]);
                    if num_frames > 1 {
                        return true;
                    }
                }
            }
            return false;
        }
        if chunk_type == b"IDAT" || chunk_type == b"IEND" {
            break;
        }
        let Some(next) = payload_start.checked_add(len).and_then(|v| v.checked_add(4)) else {
            break;
        };
        if next <= off {
            break;
        }
        off = next;
    }
    false
}

fn ftyp_has_brand(data: &[u8], targets: &[&[u8; 4]]) -> bool {
    if data.len() < 12 || &data[4..8] != b"ftyp" {
        return false;
    }
    let major = &data[8..12];
    if targets.iter().any(|t| major == t.as_slice()) {
        return true;
    }
    let box_len = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
    let end = if box_len == 0 {
        data.len()
    } else {
        box_len.min(data.len())
    };
    let mut i = 16usize;
    while i + 4 <= end {
        let brand = &data[i..i + 4];
        if targets.iter().any(|t| brand == t.as_slice()) {
            return true;
        }
        i += 4;
    }
    false
}

fn is_avif_animated(data: &[u8]) -> bool {
    ftyp_has_brand(data, &[b"avis"])
}

fn is_heif_sequence(data: &[u8]) -> bool {
    ftyp_has_brand(data, &[b"msf1", b"hevs", b"hevm"])
}

/// Detect image format primarily from magic bytes, falling back to file extension.
pub fn detect_format(input: &[u8], file_name_hint: Option<&str>) -> Option<ImageFormat> {
    if let Some(fmt) = detect_from_magic(input) {
        return Some(fmt);
    }
    if let Some(name) = file_name_hint {
        if let Some((_, ext)) = name.rsplit_once('.') {
            return ImageFormat::from_extension(ext);
        }
    }
    None
}

fn detect_from_magic(data: &[u8]) -> Option<ImageFormat> {
    if data.len() >= 3 && data[0] == 0xFF && data[1] == 0xD8 && data[2] == 0xFF {
        return Some(ImageFormat::Jpeg);
    }
    if data.len() >= 8 && data[..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        return Some(ImageFormat::Png);
    }
    if data.len() >= 6 && (&data[..6] == b"GIF87a" || &data[..6] == b"GIF89a") {
        return Some(ImageFormat::Gif);
    }
    if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        return Some(ImageFormat::Webp);
    }
    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        let major = &data[8..12];
        if major == b"avif" || major == b"avis" {
            return Some(ImageFormat::Avif);
        }
        if matches!(
            major,
            b"heic" | b"heix" | b"hevc" | b"hevx" | b"heim" | b"heis" | b"hevm" | b"hevs"
        ) {
            return Some(ImageFormat::Heic);
        }
        // Inspect compatible brands inside ftyp box for mif1/msf1 containers
        let box_len = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
        let end = box_len.min(data.len());
        let mut i = 16;
        let mut has_heic = false;
        while i + 4 <= end {
            let brand = &data[i..i + 4];
            if brand == b"avif" || brand == b"avis" {
                return Some(ImageFormat::Avif);
            }
            if matches!(
                brand,
                b"heic" | b"heix" | b"hevc" | b"hevx" | b"heim" | b"heis" | b"mif1" | b"msf1"
            ) {
                has_heic = true;
            }
            i += 4;
        }
        if has_heic {
            return Some(ImageFormat::Heic);
        }
    }
    if looks_like_svg(data) {
        return Some(ImageFormat::Svg);
    }
    None
}

fn looks_like_svg(data: &[u8]) -> bool {
    let head = &data[..data.len().min(2048)];
    let Ok(text) = std::str::from_utf8(head) else {
        return false;
    };
    let lower = text.trim_start_matches('\u{feff}').trim_start().to_ascii_lowercase();
    if lower.starts_with("<svg") {
        return true;
    }
    if lower.starts_with("<?xml") || lower.starts_with("<!doctype svg") || lower.starts_with("<!--")
    {
        return lower.contains("<svg");
    }
    false
}
