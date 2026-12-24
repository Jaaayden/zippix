use std::borrow::Cow;
use std::io::Cursor;

#[cfg(feature = "native-oxipng")]
use oxipng::{optimize_from_memory, FilterStrategy, Options as OxiOptions, StripChunks};
use png::{BitDepth, ColorType, Compression, Decoder, Encoder, Filter, Info, Limits, Transformations};
use rgb::FromSlice;

use crate::metadata::EncodeMetadata;
use crate::{DecodedImage, ZippixError};

fn png_limits() -> Limits {
    Limits {
        #[cfg(not(target_arch = "wasm32"))]
        bytes: 1024 * 1024 * 1024, // 1 GiB for huge panoramas / scientific PNGs
        #[cfg(target_arch = "wasm32")]
        bytes: 256 * 1024 * 1024, // 256 MiB inside browser memory
    }
}

pub fn dimensions(input: &[u8]) -> Result<(u32, u32), ZippixError> {
    let decoder = Decoder::new_with_limits(Cursor::new(input), png_limits());
    let reader = decoder
        .read_info()
        .map_err(|e| ZippixError::Decode(format!("PNG header read failed: {e}")))?;
    let info = reader.info();
    Ok((info.width, info.height))
}

pub fn decode(input: &[u8]) -> Result<DecodedImage, ZippixError> {
    Ok(decode_with_icc(input)?.0)
}

pub fn decode_with_icc(input: &[u8]) -> Result<(DecodedImage, Option<Vec<u8>>), ZippixError> {
    let mut decoder = Decoder::new_with_limits(Cursor::new(input), png_limits());
    decoder.set_transformations(Transformations::normalize_to_color8() | Transformations::ALPHA);
    let mut reader = decoder
        .read_info()
        .map_err(|e| ZippixError::Decode(format!("PNG decode failed: {e}")))?;
    let icc = reader
        .info()
        .icc_profile
        .as_deref()
        .filter(|b| !b.is_empty())
        .map(|b| b.to_vec());
    let mut buf = vec![
        0;
        reader
            .output_buffer_size()
            .ok_or_else(|| ZippixError::Decode("PNG image dimensions too large".into()))?
    ];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| ZippixError::Decode(format!("PNG frame read failed: {e}")))?;
    let bytes = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        ColorType::Rgba => bytes.to_vec(),
        ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width as usize) * (info.height as usize) * 4);
            for c in bytes.as_chunks::<3>().0 {
                out.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
            out
        }
        ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((info.width as usize) * (info.height as usize) * 4);
            for c in bytes.as_chunks::<2>().0 {
                out.extend_from_slice(&[c[0], c[0], c[0], c[1]]);
            }
            out
        }
        ColorType::Grayscale => {
            let mut out = Vec::with_capacity((info.width as usize) * (info.height as usize) * 4);
            for &g in bytes {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        ColorType::Indexed => {
            return Err(ZippixError::Decode(
                "PNG indexed color was not expanded".into(),
            ));
        }
    };
    Ok((
        DecodedImage {
            width: info.width,
            height: info.height,
            rgba,
        },
        icc,
    ))
}

#[cfg(feature = "native-oxipng")]
pub fn optimize_lossless(input: &[u8]) -> Result<Vec<u8>, ZippixError> {
    let opts = OxiOptions::from_preset(2);
    optimize_from_memory(input, &opts)
        .map_err(|e| ZippixError::Encode(format!("PNG lossless optimization failed: {e}")))
}

#[cfg(not(feature = "native-oxipng"))]
pub fn optimize_lossless(input: &[u8]) -> Result<Vec<u8>, ZippixError> {
    let decoded = decode(input)?;
    let reencoded = encode_rgba_lossless(&decoded)?;
    if reencoded.len() < input.len() {
        Ok(reencoded)
    } else {
        Ok(input.to_vec())
    }
}

#[cfg(feature = "native-oxipng")]
pub fn optimize_lossless_with_meta(
    input: &[u8],
    preserve_exif: bool,
    preserve_icc: bool,
) -> Result<Vec<u8>, ZippixError> {
    let mut opts = OxiOptions::from_preset(2);
    opts.strip = match (preserve_exif, preserve_icc) {
        (true, true) => StripChunks::None,
        (false, true) => StripChunks::Safe,
        (false, false) => StripChunks::All,
        (true, false) => StripChunks::None, // Caller avoids fast path for (true, false)
    };
    optimize_from_memory(input, &opts)
        .map_err(|e| ZippixError::Encode(format!("PNG lossless optimization failed: {e}")))
}

#[cfg(not(feature = "native-oxipng"))]
pub fn optimize_lossless_with_meta(
    input: &[u8],
    preserve_exif: bool,
    preserve_icc: bool,
) -> Result<Vec<u8>, ZippixError> {
    let (decoded, icc) = decode_with_icc(input)?;
    let meta = EncodeMetadata {
        exif: if preserve_exif {
            crate::exif::extract_normalized_exif(input)
        } else {
            None
        },
        icc_profile: if preserve_icc { icc } else { None },
    };
    let reencoded = encode_rgba_lossless_with_meta(&decoded, &meta)?;
    if reencoded.len() < input.len() {
        Ok(reencoded)
    } else {
        Ok(input.to_vec())
    }
}

fn attach_meta<'a>(info: &mut Info<'a>, meta: &'a EncodeMetadata) {
    if let Some(icc) = meta.icc_profile.as_deref().filter(|b| !b.is_empty()) {
        info.icc_profile = Some(Cow::Borrowed(icc));
    }
    if let Some(exif) = meta.exif.as_deref().filter(|b| !b.is_empty()) {
        info.exif_metadata = Some(Cow::Borrowed(exif));
    }
}

pub fn encode_rgba_lossless(img: &DecodedImage) -> Result<Vec<u8>, ZippixError> {
    encode_rgba_lossless_with_meta(img, &EncodeMetadata::default())
}

#[cfg(feature = "native-oxipng")]
fn optimize_indexed_lossless(input: &[u8]) -> Result<Vec<u8>, ZippixError> {
    let mut opts = OxiOptions::from_preset(1);
    opts.filters.retain(|f| *f == FilterStrategy::NONE);
    optimize_from_memory(input, &opts)
        .map_err(|e| ZippixError::Encode(format!("PNG indexed optimization failed: {e}")))
}

/// Run final lossless optimization on a probed indexed PNG (no-op without `native-oxipng`).
pub fn finalize_indexed_png(png_bytes: Vec<u8>) -> Vec<u8> {
    #[cfg(feature = "native-oxipng")]
    {
        match optimize_indexed_lossless(&png_bytes) {
            Ok(opt) if opt.len() < png_bytes.len() => opt,
            _ => png_bytes,
        }
    }
    #[cfg(not(feature = "native-oxipng"))]
    {
        png_bytes
    }
}

/// Fast lossless PNG encoder without oxipng (for lossless high-res previews of HEIC/AVIF).
pub fn encode_rgba_fast_png(img: &DecodedImage) -> Result<Vec<u8>, ZippixError> {
    let has_alpha = img.has_transparency();
    let mut out = Vec::new();
    {
        let mut info = Info::with_size(img.width, img.height);
        info.bit_depth = BitDepth::Eight;
        if has_alpha {
            info.color_type = ColorType::Rgba;
            let mut encoder = Encoder::with_info(&mut out, info)
                .map_err(|e| ZippixError::Encode(format!("PNG encoder init failed: {e}")))?;
            encoder.set_compression(Compression::Fast);
            let mut writer = encoder
                .write_header()
                .map_err(|e| ZippixError::Encode(format!("PNG header write failed: {e}")))?;
            writer
                .write_image_data(&img.rgba)
                .map_err(|e| ZippixError::Encode(format!("PNG pixel write failed: {e}")))?;
        } else {
            info.color_type = ColorType::Rgb;
            let mut rgb = Vec::with_capacity((img.width as usize) * (img.height as usize) * 3);
            for p in img.rgba.as_chunks::<4>().0 {
                rgb.extend_from_slice(&[p[0], p[1], p[2]]);
            }
            let mut encoder = Encoder::with_info(&mut out, info)
                .map_err(|e| ZippixError::Encode(format!("PNG encoder init failed: {e}")))?;
            encoder.set_compression(Compression::Fast);
            let mut writer = encoder
                .write_header()
                .map_err(|e| ZippixError::Encode(format!("PNG header write failed: {e}")))?;
            writer
                .write_image_data(&rgb)
                .map_err(|e| ZippixError::Encode(format!("PNG pixel write failed: {e}")))?;
        }
    }
    Ok(out)
}

pub fn encode_rgba_lossless_with_meta(
    img: &DecodedImage,
    meta: &EncodeMetadata,
) -> Result<Vec<u8>, ZippixError> {
    let has_alpha = img.has_transparency();
    let initial_compression = if cfg!(feature = "native-oxipng") {
        Compression::Fastest
    } else {
        Compression::High
    };
    let mut out = Vec::new();
    {
        let mut info = Info::with_size(img.width, img.height);
        info.bit_depth = BitDepth::Eight;
        attach_meta(&mut info, meta);

        if has_alpha {
            info.color_type = ColorType::Rgba;
            let mut encoder = Encoder::with_info(&mut out, info)
                .map_err(|e| ZippixError::Encode(format!("PNG encoder init failed: {e}")))?;
            encoder.set_compression(initial_compression);
            let mut writer = encoder
                .write_header()
                .map_err(|e| ZippixError::Encode(format!("PNG header write failed: {e}")))?;
            writer
                .write_image_data(&img.rgba)
                .map_err(|e| ZippixError::Encode(format!("PNG pixel write failed: {e}")))?;
        } else {
            info.color_type = ColorType::Rgb;
            let mut rgb = Vec::with_capacity((img.width as usize) * (img.height as usize) * 3);
            for p in img.rgba.as_chunks::<4>().0 {
                rgb.extend_from_slice(&[p[0], p[1], p[2]]);
            }
            let mut encoder = Encoder::with_info(&mut out, info)
                .map_err(|e| ZippixError::Encode(format!("PNG encoder init failed: {e}")))?;
            encoder.set_compression(initial_compression);
            let mut writer = encoder
                .write_header()
                .map_err(|e| ZippixError::Encode(format!("PNG header write failed: {e}")))?;
            writer
                .write_image_data(&rgb)
                .map_err(|e| ZippixError::Encode(format!("PNG pixel write failed: {e}")))?;
        }
    }
    #[cfg(feature = "native-oxipng")]
    {
        // OxiOptions::from_preset(2) uses StripChunks::None, preserving attached iCCP/eXIf
        match optimize_lossless(&out) {
            Ok(opt) if opt.len() < out.len() => Ok(opt),
            _ => Ok(out),
        }
    }
    #[cfg(not(feature = "native-oxipng"))]
    {
        Ok(out)
    }
}

pub fn encode_with_strength(img: &DecodedImage, strength: u8) -> Result<Vec<u8>, ZippixError> {
    encode_with_strength_and_meta(img, strength, &EncodeMetadata::default())
}

pub fn encode_with_strength_and_meta(
    img: &DecodedImage,
    strength: u8,
    meta: &EncodeMetadata,
) -> Result<Vec<u8>, ZippixError> {
    if strength == 0 {
        return encode_rgba_lossless_with_meta(img, meta);
    }
    let (min_q, max_q) = match strength {
        1 => (82, 98),
        2 => (72, 92),
        3 => (62, 85),
        4 => (52, 78),
        5 => (42, 70),
        6 => (34, 63),
        7 => (26, 56),
        8 => (18, 50),
        9 => (10, 44),
        _ => (0, 38),
    };
    let speed = if strength <= 2 {
        4
    } else if strength <= 5 {
        5
    } else {
        6
    };
    encode_quantized_inner(img, min_q, max_q, speed, meta, true)
}

pub fn encode_quantized(
    img: &DecodedImage,
    min_q: u8,
    max_q: u8,
) -> Result<Vec<u8>, ZippixError> {
    encode_quantized_with_meta(img, min_q, max_q, &EncodeMetadata::default())
}

pub fn encode_quantized_with_meta(
    img: &DecodedImage,
    min_q: u8,
    max_q: u8,
    meta: &EncodeMetadata,
) -> Result<Vec<u8>, ZippixError> {
    encode_quantized_inner(img, min_q, max_q, 4, meta, true)
}

/// Fast quantized PNG probe used during target-size binary search (skips oxipng).
pub fn encode_quantized_probe_with_meta(
    img: &DecodedImage,
    min_q: u8,
    max_q: u8,
    meta: &EncodeMetadata,
) -> Result<Vec<u8>, ZippixError> {
    encode_quantized_inner(img, min_q, max_q, 5, meta, false)
}

fn encode_quantized_inner(
    img: &DecodedImage,
    min_q: u8,
    max_q: u8,
    speed: i32,
    meta: &EncodeMetadata,
    run_oxipng: bool,
) -> Result<Vec<u8>, ZippixError> {
    let mut liq = imagequant::new();
    liq.set_speed(speed)
        .map_err(|e| ZippixError::Encode(format!("imagequant config failed: {e}")))?;
    liq.set_quality(min_q, max_q)
        .map_err(|e| ZippixError::Encode(format!("imagequant quality config failed: {e}")))?;

    let mut iq_img = liq
        .new_image_borrowed(
            img.rgba.as_rgba(),
            img.width as usize,
            img.height as usize,
            0.0,
        )
        .map_err(|e| ZippixError::Encode(format!("imagequant image creation failed: {e}")))?;

    let mut res = match liq.quantize(&mut iq_img) {
        Ok(r) => r,
        Err(_) => {
            liq.set_quality(0, max_q.max(40)).ok();
            match liq.quantize(&mut iq_img) {
                Ok(r) => r,
                Err(_) => {
                    return if run_oxipng {
                        encode_rgba_lossless_with_meta(img, meta)
                    } else {
                        encode_rgba_fast_png(img)
                    };
                }
            }
        }
    };

    res.set_dithering_level(0.85)
        .map_err(|e| ZippixError::Encode(format!("imagequant dithering config failed: {e}")))?;
    let (palette, indexed) = res
        .remapped(&mut iq_img)
        .map_err(|e| ZippixError::Encode(format!("imagequant remap failed: {e}")))?;

    let mut plte = Vec::with_capacity(palette.len() * 3);
    let mut trns = Vec::with_capacity(palette.len());
    let mut has_trns = false;
    for c in &palette {
        plte.push(c.r);
        plte.push(c.g);
        plte.push(c.b);
        trns.push(c.a);
        if c.a < 255 {
            has_trns = true;
        }
    }

    if has_trns {
        while trns.last() == Some(&255) {
            trns.pop();
        }
    }

    let compression = if run_oxipng && cfg!(feature = "native-oxipng") {
        Compression::Fastest
    } else if run_oxipng {
        Compression::High
    } else {
        Compression::Fast
    };

    let mut out = Vec::new();
    {
        let mut info = Info::with_size(img.width, img.height);
        info.color_type = ColorType::Indexed;
        info.bit_depth = BitDepth::Eight;
        info.palette = Some(Cow::Owned(plte));
        if has_trns && !trns.is_empty() {
            info.trns = Some(Cow::Owned(trns));
        }
        attach_meta(&mut info, meta);

        let mut encoder = Encoder::with_info(&mut out, info)
            .map_err(|e| ZippixError::Encode(format!("PNG encoder init failed: {e}")))?;
        encoder.set_compression(compression);
        encoder.set_filter(Filter::NoFilter);
        let mut writer = encoder
            .write_header()
            .map_err(|e| ZippixError::Encode(format!("PNG header write failed: {e}")))?;
        writer
            .write_image_data(&indexed)
            .map_err(|e| ZippixError::Encode(format!("PNG palette write failed: {e}")))?;
    }

    if run_oxipng {
        Ok(finalize_indexed_png(out))
    } else {
        Ok(out)
    }
}
