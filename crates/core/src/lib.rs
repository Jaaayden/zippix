use serde::{Deserialize, Serialize};
use thiserror::Error;

pub mod codecs;
pub mod detect;
pub mod exif;
pub mod resize;

pub use detect::detect_format;

#[derive(Debug, Error)]
pub enum ZippixError {
    #[error("不支持或无法识别的图片格式")]
    UnsupportedFormat,

    #[error("当前平台暂不支持 {0} 格式")]
    PlatformUnsupported(String),

    #[error("图片解码失败：{0}")]
    Decode(String),

    #[error("图片编码失败：{0}")]
    Encode(String),

    #[error("图片缩放失败：{0}")]
    Resize(String),

    #[error("无法压缩到指定大小（目标 {target_bytes} B，当前最小约 {smallest_bytes} B）")]
    CannotReachTargetSize {
        smallest_bytes: u64,
        target_bytes: u64,
    },

    #[error("无效参数：{0}")]
    InvalidOptions(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageFormat {
    Jpeg,
    Png,
    Webp,
    Avif,
    Gif,
    Svg,
    Heic,
}

impl ImageFormat {
    pub fn extension(self) -> &'static str {
        match self {
            ImageFormat::Jpeg => "jpg",
            ImageFormat::Png => "png",
            ImageFormat::Webp => "webp",
            ImageFormat::Avif => "avif",
            ImageFormat::Gif => "gif",
            ImageFormat::Svg => "svg",
            ImageFormat::Heic => "heic",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            ImageFormat::Jpeg => "JPG",
            ImageFormat::Png => "PNG",
            ImageFormat::Webp => "WebP",
            ImageFormat::Avif => "AVIF",
            ImageFormat::Gif => "GIF",
            ImageFormat::Svg => "SVG",
            ImageFormat::Heic => "HEIC",
        }
    }

    pub fn mime_type(self) -> &'static str {
        match self {
            ImageFormat::Jpeg => "image/jpeg",
            ImageFormat::Png => "image/png",
            ImageFormat::Webp => "image/webp",
            ImageFormat::Avif => "image/avif",
            ImageFormat::Gif => "image/gif",
            ImageFormat::Svg => "image/svg+xml",
            ImageFormat::Heic => "image/heic",
        }
    }

    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.trim().trim_start_matches('.').to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => Some(ImageFormat::Jpeg),
            "png" => Some(ImageFormat::Png),
            "webp" => Some(ImageFormat::Webp),
            "avif" => Some(ImageFormat::Avif),
            "gif" => Some(ImageFormat::Gif),
            "svg" => Some(ImageFormat::Svg),
            "heic" | "heif" => Some(ImageFormat::Heic),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TargetFormat {
    #[default]
    Original,
    Webp,
    Avif,
    Png,
    Jpeg,
    Heic,
}

impl TargetFormat {
    pub fn resolve(self, input: ImageFormat) -> ImageFormat {
        match self {
            TargetFormat::Original => input,
            TargetFormat::Webp => ImageFormat::Webp,
            TargetFormat::Avif => ImageFormat::Avif,
            TargetFormat::Png => ImageFormat::Png,
            TargetFormat::Jpeg => ImageFormat::Jpeg,
            TargetFormat::Heic => ImageFormat::Heic,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ResizeMode {
    #[default]
    Contain,
    Stretch,
    Crop,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ResizeOptions {
    pub width: Option<u32>,
    pub height: Option<u32>,
    #[serde(default = "default_true")]
    pub keep_aspect_ratio: bool,
    #[serde(default)]
    pub mode: ResizeMode,
}

fn default_true() -> bool {
    true
}

impl ResizeOptions {
    pub fn is_active(&self) -> bool {
        self.width.is_some_and(|w| w > 0) || self.height.is_some_and(|h| h > 0)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CompressionMode {
    Strength { value: u8 },
    #[serde(rename_all = "camelCase")]
    TargetSize { max_bytes: u64 },
}

impl Default for CompressionMode {
    fn default() -> Self {
        CompressionMode::Strength { value: 2 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CompressOptions {
    #[serde(default)]
    pub resize: ResizeOptions,
    #[serde(default)]
    pub mode: CompressionMode,
    #[serde(default)]
    pub target_format: TargetFormat,
    #[serde(default)]
    pub preserve_exif: bool,
}

#[derive(Debug, Clone)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    /// Straight-alpha RGBA8 pixels (`width * height * 4` bytes).
    pub rgba: Vec<u8>,
}

impl DecodedImage {
    pub fn has_transparency(&self) -> bool {
        self.rgba.as_chunks::<4>().0.iter().any(|p| p[3] < 255)
    }

    pub fn to_rgb_on_white(&self) -> Vec<u8> {
        let mut rgb = Vec::with_capacity((self.width as usize) * (self.height as usize) * 3);
        for p in self.rgba.as_chunks::<4>().0 {
            let a = p[3] as u32;
            if a == 255 {
                rgb.push(p[0]);
                rgb.push(p[1]);
                rgb.push(p[2]);
            } else if a == 0 {
                rgb.extend_from_slice(&[255, 255, 255]);
            } else {
                let inv = 255 - a;
                let r = (p[0] as u32 * a + 255 * inv + 127) / 255;
                let g = (p[1] as u32 * a + 255 * inv + 127) / 255;
                let b = (p[2] as u32 * a + 255 * inv + 127) / 255;
                rgb.push(r.min(255) as u8);
                rgb.push(g.min(255) as u8);
                rgb.push(b.min(255) as u8);
            }
        }
        rgb
    }
}

#[derive(Debug, Clone)]
pub struct CompressOutcome {
    pub bytes: Vec<u8>,
    pub input_format: ImageFormat,
    pub output_format: ImageFormat,
    pub original_width: u32,
    pub original_height: u32,
    pub output_width: u32,
    pub output_height: u32,
    pub skipped_no_savings: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformCapabilities {
    pub heic_decode: bool,
    pub heic_encode: bool,
    pub animated_webp: bool,
}

pub fn platform_capabilities() -> PlatformCapabilities {
    let (heic_decode, heic_encode) = codecs::heic::capabilities();
    PlatformCapabilities {
        heic_decode,
        heic_encode,
        animated_webp: false,
    }
}

/// Strength `0..=10` mapped to standard lossy quality (0 = near-lossless/convert-only).
pub fn strength_to_quality(strength: u8) -> u8 {
    const TABLE: [u8; 11] = [96, 92, 86, 80, 74, 68, 62, 55, 48, 40, 32];
    TABLE[strength.min(10) as usize]
}

/// Decode any supported format to RGBA8 with EXIF orientation automatically applied.
pub fn decode_to_rgba(
    input: &[u8],
    file_name_hint: Option<&str>,
) -> Result<(DecodedImage, ImageFormat), ZippixError> {
    let format = detect_format(input, file_name_hint).ok_or(ZippixError::UnsupportedFormat)?;
    let img = match format {
        ImageFormat::Jpeg => {
            let decoded = codecs::jpeg::decode(input)?;
            let orient = exif::read_orientation(input);
            exif::apply_orientation(decoded, orient)
        }
        ImageFormat::Png => {
            let decoded = codecs::png::decode(input)?;
            let orient = exif::read_orientation(input);
            exif::apply_orientation(decoded, orient)
        }
        ImageFormat::Webp => {
            let decoded = codecs::webp::decode(input)?;
            let orient = exif::read_orientation(input);
            exif::apply_orientation(decoded, orient)
        }
        ImageFormat::Avif => codecs::avif::decode(input)?,
        ImageFormat::Gif => codecs::gif::decode_first_frame(input)?,
        ImageFormat::Svg => codecs::svg::render_to_rgba(input, None, None)?,
        ImageFormat::Heic => codecs::heic::decode(input)?,
    };
    Ok((img, format))
}

/// Decode + resize any supported image to RGBA8 (used by WASM lossy WebP bridge & thumbnails).
pub fn decode_and_resize(
    input: &[u8],
    file_name_hint: Option<&str>,
    resize_opts: &ResizeOptions,
) -> Result<(DecodedImage, ImageFormat, u32, u32), ZippixError> {
    let format = detect_format(input, file_name_hint).ok_or(ZippixError::UnsupportedFormat)?;
    if format == ImageFormat::Svg && resize_opts.is_active() {
        let base = codecs::svg::render_to_rgba(input, resize_opts.width, resize_opts.height)?;
        let (ow, oh) = (base.width, base.height);
        let resized = resize::resize_image(&base, resize_opts)?;
        return Ok((resized, format, ow, oh));
    }
    let (decoded, fmt) = decode_to_rgba(input, file_name_hint)?;
    let (ow, oh) = (decoded.width, decoded.height);
    let resized = resize::resize_image(&decoded, resize_opts)?;
    Ok((resized, fmt, ow, oh))
}

/// Decode + fast bilinear downscale into a tiny JPEG thumbnail (~1-3 KB).
pub fn make_thumbnail_jpeg(
    input: &[u8],
    file_name_hint: Option<&str>,
    max_dim: u32,
) -> Result<Vec<u8>, ZippixError> {
    let dim = max_dim.clamp(32, 256);
    let resize_opts = ResizeOptions {
        width: Some(dim),
        height: Some(dim),
        keep_aspect_ratio: true,
        mode: ResizeMode::Contain,
    };
    let format = detect_format(input, file_name_hint).ok_or(ZippixError::UnsupportedFormat)?;
    let img = if format == ImageFormat::Svg {
        codecs::svg::render_to_rgba(input, Some(dim), Some(dim))?
    } else {
        let (decoded, _) = decode_to_rgba(input, file_name_hint)?;
        if decoded.width <= dim && decoded.height <= dim {
            decoded
        } else {
            resize::resize_image_fast(&decoded, &resize_opts)?
        }
    };
    codecs::jpeg::encode(&img, 75)
}

/// Encode already-decoded RGBA8 image according to options (used by WASM HEIC bridge too).
pub fn compress_rgba(
    img: &DecodedImage,
    input_format: ImageFormat,
    opts: &CompressOptions,
) -> Result<CompressOutcome, ZippixError> {
    let orig_w = img.width;
    let orig_h = img.height;
    let resized = resize::resize_image(img, &opts.resize)?;
    let output_format = opts.target_format.resolve(input_format);

    let bytes = encode_for_mode(&resized, output_format, opts.mode)?;
    Ok(CompressOutcome {
        bytes,
        input_format,
        output_format,
        original_width: orig_w,
        original_height: orig_h,
        output_width: resized.width,
        output_height: resized.height,
        skipped_no_savings: false,
        note: None,
    })
}

/// Full compression & conversion pipeline for encoded image bytes.
pub fn compress_bytes(
    input: &[u8],
    file_name_hint: Option<&str>,
    opts: &CompressOptions,
) -> Result<CompressOutcome, ZippixError> {
    let input_format =
        detect_format(input, file_name_hint).ok_or(ZippixError::UnsupportedFormat)?;
    let output_format = opts.target_format.resolve(input_format);

    // Special path: SVG -> SVG vector optimization
    if input_format == ImageFormat::Svg && output_format == ImageFormat::Svg {
        let strength = match opts.mode {
            CompressionMode::Strength { value } => value.min(10),
            CompressionMode::TargetSize { .. } => 6,
        };
        let (orig_w, orig_h) = codecs::svg::svg_dimensions(input).unwrap_or((0, 0));
        let optimized = codecs::svg::optimize_svg(input, strength)?;
        let (out_bytes, skipped) = if optimized.len() >= input.len() && !opts.resize.is_active() {
            (input.to_vec(), true)
        } else {
            (optimized, false)
        };
        if let CompressionMode::TargetSize { max_bytes } = opts.mode {
            if out_bytes.len() as u64 > max_bytes {
                return Err(ZippixError::CannotReachTargetSize {
                    smallest_bytes: out_bytes.len() as u64,
                    target_bytes: max_bytes,
                });
            }
        }
        return Ok(CompressOutcome {
            bytes: out_bytes,
            input_format,
            output_format,
            original_width: orig_w,
            original_height: orig_h,
            output_width: orig_w,
            output_height: orig_h,
            skipped_no_savings: skipped,
            note: None,
        });
    }

    // Special path: GIF -> GIF preserving animation
    if input_format == ImageFormat::Gif && output_format == ImageFormat::Gif {
        let outcome = codecs::gif::compress_animated(input, opts)?;
        return Ok(outcome);
    }

    // Special path: SVG -> Raster rendered at requested dimensions for crisp vector output
    if input_format == ImageFormat::Svg {
        let base = codecs::svg::render_to_rgba(input, opts.resize.width, opts.resize.height)?;
        let orig_dims = codecs::svg::svg_dimensions(input).unwrap_or((base.width, base.height));
        let resized = resize::resize_image(&base, &opts.resize)?;
        let bytes = encode_for_mode(&resized, output_format, opts.mode)?;
        return Ok(CompressOutcome {
            bytes,
            input_format,
            output_format,
            original_width: orig_dims.0,
            original_height: orig_dims.1,
            output_width: resized.width,
            output_height: resized.height,
            skipped_no_savings: false,
            note: Some(format!("SVG 已栅格化为 {}", output_format.display_name())),
        });
    }

    // Special path: PNG strength 0 without resize -> lossless oxipng directly on original bytes
    if input_format == ImageFormat::Png
        && output_format == ImageFormat::Png
        && !opts.resize.is_active()
        && matches!(opts.mode, CompressionMode::Strength { value: 0 })
    {
        let (orig_w, orig_h) = codecs::png::dimensions(input)?;
        let optimized = codecs::png::optimize_lossless(input)?;
        let skipped = optimized.len() >= input.len();
        return Ok(CompressOutcome {
            bytes: if skipped { input.to_vec() } else { optimized },
            input_format,
            output_format,
            original_width: orig_w,
            original_height: orig_h,
            output_width: orig_w,
            output_height: orig_h,
            skipped_no_savings: skipped,
            note: None,
        });
    }

    // Standard raster pipeline
    let (decoded, _) = decode_to_rgba(input, file_name_hint)?;
    let orig_w = decoded.width;
    let orig_h = decoded.height;
    let resized = resize::resize_image(&decoded, &opts.resize)?;
    let no_resize = orig_w == resized.width && orig_h == resized.height;

    let mut note = None;
    if input_format == ImageFormat::Gif && output_format != ImageFormat::Gif {
        note = Some(format!(
            "GIF 动图已取首帧转为 {}",
            output_format.display_name()
        ));
    }

    let encoded = encode_for_mode(&resized, output_format, opts.mode)?;

    // Anti-regression guard: never enlarge file when keeping original format & dimensions
    let skipped_no_savings =
        output_format == input_format && no_resize && encoded.len() >= input.len();
    let final_bytes = if skipped_no_savings {
        input.to_vec()
    } else {
        encoded
    };

    Ok(CompressOutcome {
        bytes: final_bytes,
        input_format,
        output_format,
        original_width: orig_w,
        original_height: orig_h,
        output_width: resized.width,
        output_height: resized.height,
        skipped_no_savings,
        note,
    })
}

fn encode_for_mode(
    img: &DecodedImage,
    target: ImageFormat,
    mode: CompressionMode,
) -> Result<Vec<u8>, ZippixError> {
    match mode {
        CompressionMode::Strength { value } => encode_with_strength(img, target, value.min(10)),
        CompressionMode::TargetSize { max_bytes } => {
            encode_target_size(img, target, max_bytes)
        }
    }
}

fn encode_with_strength(
    img: &DecodedImage,
    target: ImageFormat,
    strength: u8,
) -> Result<Vec<u8>, ZippixError> {
    match target {
        ImageFormat::Jpeg => codecs::jpeg::encode(img, strength_to_quality(strength)),
        ImageFormat::Png => codecs::png::encode_with_strength(img, strength),
        ImageFormat::Webp => {
            if strength == 0 {
                codecs::webp::encode_lossless(img)
            } else {
                codecs::webp::encode_lossy(img, strength_to_quality(strength))
            }
        }
        ImageFormat::Avif => {
            let quality = match strength {
                0 => 95.0,
                1 => 86.0,
                2 => 78.0,
                3 => 70.0,
                4 => 63.0,
                5 => 56.0,
                6 => 49.0,
                7 => 43.0,
                8 => 37.0,
                9 => 31.0,
                _ => 25.0,
            };
            let speed = if strength <= 2 { 6 } else { 7 };
            codecs::avif::encode(img, quality, speed)
        }
        ImageFormat::Heic => codecs::heic::encode(img, strength_to_quality(strength)),
        ImageFormat::Gif => codecs::gif::encode_single_frame(img, strength),
        ImageFormat::Svg => Err(ZippixError::Encode("位图无法转换为矢量 SVG".into())),
    }
}

fn encode_at_quality(
    img: &DecodedImage,
    target: ImageFormat,
    quality: u8,
) -> Result<Vec<u8>, ZippixError> {
    let q = quality.clamp(5, 98);
    match target {
        ImageFormat::Jpeg => codecs::jpeg::encode(img, q),
        ImageFormat::Webp => codecs::webp::encode_lossy(img, q),
        ImageFormat::Avif => codecs::avif::encode(img, q as f32, 7),
        ImageFormat::Heic => codecs::heic::encode(img, q),
        ImageFormat::Png => {
            let min_q = q.saturating_sub(25);
            codecs::png::encode_quantized(img, min_q, q)
        }
        ImageFormat::Gif => {
            let strength = ((100u8.saturating_sub(q)) / 9).clamp(1, 10);
            codecs::gif::encode_single_frame(img, strength)
        }
        ImageFormat::Svg => Err(ZippixError::Encode("位图无法转换为矢量 SVG".into())),
    }
}

/// Binary search up to 6 iterations to find highest quality fitting `<= max_bytes`.
fn encode_target_size(
    img: &DecodedImage,
    target: ImageFormat,
    max_bytes: u64,
) -> Result<Vec<u8>, ZippixError> {
    if max_bytes == 0 {
        return Err(ZippixError::InvalidOptions("目标大小必须大于 0".into()));
    }

    let mut lo: u8 = 5;
    let mut hi: u8 = 98;
    let mut best: Option<Vec<u8>> = None;
    let mut smallest: Option<Vec<u8>> = None;

    for _ in 0..6 {
        if lo > hi {
            break;
        }
        let mid = lo + (hi - lo) / 2;
        let data = encode_at_quality(img, target, mid)?;
        let len = data.len() as u64;
        if smallest.as_ref().is_none_or(|s| len < s.len() as u64) {
            smallest = Some(data.clone());
        }
        if len <= max_bytes {
            best = Some(data);
            if mid == u8::MAX {
                break;
            }
            lo = mid.saturating_add(1);
        } else {
            if mid == 0 {
                break;
            }
            hi = mid.saturating_sub(1);
        }
    }

    if let Some(found) = best {
        return Ok(found);
    }

    // Try absolute minimum quality once if we didn't test q=5
    let min_data = encode_at_quality(img, target, 5)?;
    if (min_data.len() as u64) <= max_bytes {
        return Ok(min_data);
    }
    let smallest_bytes = smallest
        .map(|s| s.len() as u64)
        .unwrap_or(u64::MAX)
        .min(min_data.len() as u64);

    Err(ZippixError::CannotReachTargetSize {
        smallest_bytes,
        target_bytes: max_bytes,
    })
}
