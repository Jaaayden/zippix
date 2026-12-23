use std::io::Cursor;

#[cfg(feature = "native-oxipng")]
use oxipng::{optimize_from_memory, Options as OxiOptions};
use png::{BitDepth, ColorType, Compression, Decoder, Encoder, Limits, Transformations};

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
        .map_err(|e| ZippixError::Decode(format!("PNG 读取头信息失败：{e}")))?;
    let info = reader.info();
    Ok((info.width, info.height))
}

pub fn decode(input: &[u8]) -> Result<DecodedImage, ZippixError> {
    let mut decoder = Decoder::new_with_limits(Cursor::new(input), png_limits());
    decoder.set_transformations(Transformations::normalize_to_color8() | Transformations::ALPHA);
    let mut reader = decoder
        .read_info()
        .map_err(|e| ZippixError::Decode(format!("PNG 解码失败：{e}")))?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or_else(|| {
        ZippixError::Decode("PNG 图像尺寸过大".into())
    })?];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| ZippixError::Decode(format!("PNG 读取帧失败：{e}")))?;
    let bytes = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        ColorType::Rgba => bytes.to_vec(),
        ColorType::Rgb => bytes
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        ColorType::GrayscaleAlpha => bytes
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        ColorType::Grayscale => bytes.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        ColorType::Indexed => {
            return Err(ZippixError::Decode("PNG 索引色未正确展开".into()));
        }
    };
    Ok(DecodedImage {
        width: info.width,
        height: info.height,
        rgba,
    })
}

#[cfg(feature = "native-oxipng")]
pub fn optimize_lossless(input: &[u8]) -> Result<Vec<u8>, ZippixError> {
    let opts = OxiOptions::from_preset(2);
    optimize_from_memory(input, &opts)
        .map_err(|e| ZippixError::Encode(format!("PNG 无损优化失败：{e}")))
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

pub fn encode_rgba_lossless(img: &DecodedImage) -> Result<Vec<u8>, ZippixError> {
    let has_alpha = img.has_transparency();
    let mut out = Vec::new();
    {
        let mut encoder = Encoder::new(&mut out, img.width, img.height);
        encoder.set_depth(BitDepth::Eight);
        encoder.set_compression(Compression::High);
        if has_alpha {
            encoder.set_color(ColorType::Rgba);
            let mut writer = encoder
                .write_header()
                .map_err(|e| ZippixError::Encode(format!("PNG 写头失败：{e}")))?;
            writer
                .write_image_data(&img.rgba)
                .map_err(|e| ZippixError::Encode(format!("PNG 写入像素失败：{e}")))?;
        } else {
            encoder.set_color(ColorType::Rgb);
            let rgb: Vec<u8> = img
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2]])
                .collect();
            let mut writer = encoder
                .write_header()
                .map_err(|e| ZippixError::Encode(format!("PNG 写头失败：{e}")))?;
            writer
                .write_image_data(&rgb)
                .map_err(|e| ZippixError::Encode(format!("PNG 写入像素失败：{e}")))?;
        }
    }
    #[cfg(feature = "native-oxipng")]
    {
        optimize_lossless(&out)
    }
    #[cfg(not(feature = "native-oxipng"))]
    {
        Ok(out)
    }
}

pub fn encode_with_strength(img: &DecodedImage, strength: u8) -> Result<Vec<u8>, ZippixError> {
    if strength == 0 {
        return encode_rgba_lossless(img);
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
    encode_quantized(img, min_q, max_q)
}

pub fn encode_quantized(
    img: &DecodedImage,
    min_q: u8,
    max_q: u8,
) -> Result<Vec<u8>, ZippixError> {
    let pixels: Vec<imagequant::RGBA> = img
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| imagequant::RGBA::new(p[0], p[1], p[2], p[3]))
        .collect();

    let mut liq = imagequant::new();
    liq.set_speed(4)
        .map_err(|e| ZippixError::Encode(format!("imagequant 配置失败：{e}")))?;
    liq.set_quality(min_q, max_q)
        .map_err(|e| ZippixError::Encode(format!("imagequant 质量设置失败：{e}")))?;

    let mut iq_img = liq
        .new_image(pixels, img.width as usize, img.height as usize, 0.0)
        .map_err(|e| ZippixError::Encode(format!("imagequant 创建图像失败：{e}")))?;

    let mut res = match liq.quantize(&mut iq_img) {
        Ok(r) => r,
        Err(_) => {
            // If quality constraint cannot be met (e.g., photographic gradient at high min_q),
            // relax min_q gracefully once before falling back to lossless.
            liq.set_quality(0, max_q.max(40)).ok();
            match liq.quantize(&mut iq_img) {
                Ok(r) => r,
                Err(_) => return encode_rgba_lossless(img),
            }
        }
    };

    res.set_dithering_level(0.85)
        .map_err(|e| ZippixError::Encode(format!("imagequant 抖动设置失败：{e}")))?;
    let (palette, indexed) = res
        .remapped(&mut iq_img)
        .map_err(|e| ZippixError::Encode(format!("imagequant 映射失败：{e}")))?;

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

    // Trim trailing opaque 255 entries in tRNS
    if has_trns {
        while trns.last() == Some(&255) {
            trns.pop();
        }
    }

    let mut out = Vec::new();
    {
        let mut encoder = Encoder::new(&mut out, img.width, img.height);
        encoder.set_color(ColorType::Indexed);
        encoder.set_depth(BitDepth::Eight);
        encoder.set_compression(Compression::High);
        encoder.set_palette(plte);
        if has_trns && !trns.is_empty() {
            encoder.set_trns(trns);
        }
        let mut writer = encoder
            .write_header()
            .map_err(|e| ZippixError::Encode(format!("PNG 写头失败：{e}")))?;
        writer
            .write_image_data(&indexed)
            .map_err(|e| ZippixError::Encode(format!("PNG 写入调色板像素失败：{e}")))?;
    }

    // Run oxipng pass for maximum compression on native targets
    #[cfg(feature = "native-oxipng")]
    {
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
