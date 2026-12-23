use crate::ImageFormat;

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
