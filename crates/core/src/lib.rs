use serde::{Deserialize, Serialize};
use thiserror::Error;

pub mod codecs;
pub mod detect;
pub mod exif;
pub mod metadata;
pub mod resize;

pub use detect::{detect_animation, detect_format, is_gif_animated_reader, AnimationKind};
pub use metadata::EncodeMetadata;

fn append_note(slot: &mut Option<String>, msg: impl Into<String>) {
    let text = msg.into();
    match slot {
        Some(existing) if !existing.is_empty() => {
            existing.push_str("; ");
            existing.push_str(&text);
        }
        _ => *slot = Some(text),
    }
}

#[derive(Debug, Error)]
pub enum ZippixError {
    #[error("Unsupported or unrecognized image format")]
    UnsupportedFormat,

    #[error("Format not supported on this platform: {0}")]
    PlatformUnsupported(String),

    #[error("Failed to decode image: {0}")]
    Decode(String),

    #[error("Failed to encode image: {0}")]
    Encode(String),

    #[error("Failed to resize image: {0}")]
    Resize(String),

    #[error("Cannot compress to target size (target {target_bytes} B, smallest ~{smallest_bytes} B)")]
    CannotReachTargetSize {
        smallest_bytes: u64,
        target_bytes: u64,
    },

    #[error("Invalid options: {0}")]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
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
    #[serde(default = "default_true")]
    pub preserve_icc: bool,
}

impl Default for CompressOptions {
    fn default() -> Self {
        Self {
            resize: ResizeOptions::default(),
            mode: CompressionMode::default(),
            target_format: TargetFormat::default(),
            preserve_exif: false,
            preserve_icc: true,
        }
    }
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
        rgba_to_rgb_on_white(&self.rgba, self.width, self.height)
    }
}

pub(crate) fn rgba_to_rgb_on_white(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut rgb = Vec::with_capacity((width as usize) * (height as usize) * 3);
    for p in rgba.as_chunks::<4>().0 {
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

#[derive(Debug, Clone)]
pub struct ThumbnailBytes {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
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
    let (img, format, _) = decode_with_icc(input, file_name_hint)?;
    Ok((img, format))
}

/// Decode any supported format to RGBA8 (orientation applied) along with its matching ICC profile.
pub fn decode_with_icc(
    input: &[u8],
    file_name_hint: Option<&str>,
) -> Result<(DecodedImage, ImageFormat, Option<Vec<u8>>), ZippixError> {
    let format = detect_format(input, file_name_hint).ok_or(ZippixError::UnsupportedFormat)?;
    let (img, icc) = decode_with_icc_for_format(input, format, None)?;
    Ok((img, format, icc))
}

fn decode_with_icc_for_format(
    input: &[u8],
    format: ImageFormat,
    known_orientation: Option<u16>,
) -> Result<(DecodedImage, Option<Vec<u8>>), ZippixError> {
    let pair = match format {
        ImageFormat::Jpeg => {
            let (decoded, icc) = codecs::jpeg::decode_with_icc(input)?;
            let orient = known_orientation.unwrap_or_else(|| exif::read_orientation(input));
            (exif::apply_orientation(decoded, orient), icc)
        }
        ImageFormat::Png => {
            let (decoded, icc) = codecs::png::decode_with_icc(input)?;
            let orient = known_orientation.unwrap_or_else(|| exif::read_orientation(input));
            (exif::apply_orientation(decoded, orient), icc)
        }
        ImageFormat::Webp => {
            let (decoded, icc) = codecs::webp::decode_with_icc(input)?;
            let orient = known_orientation.unwrap_or_else(|| exif::read_orientation(input));
            (exif::apply_orientation(decoded, orient), icc)
        }
        ImageFormat::Avif => (codecs::avif::decode(input)?, None),
        ImageFormat::Gif => (codecs::gif::decode_first_frame(input)?, None),
        ImageFormat::Svg => (codecs::svg::render_to_rgba(input, None, None)?, None),
        ImageFormat::Heic => codecs::heic::decode_with_icc(input)?,
    };
    Ok(pair)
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

/// Fast bilinear downscale from a raw straight-alpha RGBA8 slice into a tiny baseline JPEG thumbnail.
pub fn make_thumbnail_jpeg_from_rgba(
    rgba: &[u8],
    width: u32,
    height: u32,
    max_dim: u32,
) -> Result<Vec<u8>, ZippixError> {
    let dim = max_dim.clamp(32, 256);
    if width <= dim && height <= dim {
        return codecs::jpeg::encode_fast_thumbnail_rgba(rgba, width, height, 72);
    }
    let resize_opts = ResizeOptions {
        width: Some(dim),
        height: Some(dim),
        keep_aspect_ratio: true,
        mode: ResizeMode::Contain,
    };
    let thumb = resize::resize_rgba_fast(rgba, width, height, &resize_opts)?;
    codecs::jpeg::encode_fast_thumbnail(&thumb, 72)
}

/// Fast bilinear downscale from an already-decoded RGBA8 image into a tiny baseline JPEG thumbnail.
pub fn make_thumbnail_jpeg_from_decoded(
    img: &DecodedImage,
    max_dim: u32,
) -> Result<Vec<u8>, ZippixError> {
    make_thumbnail_jpeg_from_rgba(&img.rgba, img.width, img.height, max_dim)
}

/// Extract an embedded EXIF IFD1 JPEG thumbnail from a JPEG byte slice or truncated prefix
/// (e.g., first 128 KiB), applying orientation if needed.
pub fn make_thumbnail_jpeg_from_exif_prefix(prefix: &[u8], max_dim: u32) -> Option<Vec<u8>> {
    let dim = max_dim.clamp(32, 256);
    let (raw_thumb, orientation) = exif::extract_embedded_jpeg_thumbnail(prefix)?;
    if orientation == 1 && raw_thumb.len() <= 32 * 1024 {
        if let Some((w, h)) = codecs::jpeg::probe_dimensions(&raw_thumb) {
            if w > 0 && h > 0 && w.max(h) <= (dim as usize) * 2 {
                return Some(raw_thumb);
            }
        }
    }
    let decoded = codecs::jpeg::decode(&raw_thumb).ok()?;
    let oriented = exif::apply_orientation(decoded, orientation);
    make_thumbnail_jpeg_from_decoded(&oriented, dim).ok()
}

/// Decode + fast downscale into a tiny baseline JPEG thumbnail (~1-3 KB).
/// For JPEGs, tries embedded EXIF thumbnail first, then reduced-IDCT scaled decode (`1/8`..`1/2`).
pub fn make_thumbnail_jpeg(
    input: &[u8],
    file_name_hint: Option<&str>,
    max_dim: u32,
) -> Result<Vec<u8>, ZippixError> {
    let dim = max_dim.clamp(32, 256);
    let format = detect_format(input, file_name_hint).ok_or(ZippixError::UnsupportedFormat)?;
    if format == ImageFormat::Jpeg {
        if let Some(thumb) = make_thumbnail_jpeg_from_exif_prefix(input, dim) {
            return Ok(thumb);
        }
        let scaled = codecs::jpeg::decode_scaled_for_thumbnail(input, dim)?;
        let orient = exif::read_orientation(input);
        let oriented = exif::apply_orientation(scaled, orient);
        return make_thumbnail_jpeg_from_decoded(&oriented, dim);
    }
    let img = if format == ImageFormat::Svg {
        codecs::svg::render_to_rgba(input, Some(dim), Some(dim))?
    } else {
        decode_to_rgba(input, file_name_hint)?.0
    };
    make_thumbnail_jpeg_from_decoded(&img, dim)
}

/// Encode already-decoded RGBA8 image according to options (used by WASM HEIC bridge too).
pub fn compress_rgba(
    img: &DecodedImage,
    input_format: ImageFormat,
    opts: &CompressOptions,
) -> Result<CompressOutcome, ZippixError> {
    compress_rgba_with_meta(img, input_format, opts, &EncodeMetadata::default())
}

/// Encode already-decoded RGBA8 image with optional EXIF / ICC metadata.
pub fn compress_rgba_with_meta(
    img: &DecodedImage,
    input_format: ImageFormat,
    opts: &CompressOptions,
    meta: &EncodeMetadata,
) -> Result<CompressOutcome, ZippixError> {
    let orig_w = img.width;
    let orig_h = img.height;
    let resized = resize::resize_image_cow(img, &opts.resize)?;
    let output_format = opts.target_format.resolve(input_format);

    let bytes = encode_for_mode(&resized, output_format, opts.mode, meta)?;
    let mut note = None;
    if output_format == ImageFormat::Jpeg && resized.has_transparency() {
        append_note(&mut note, "Transparency flattened onto white for JPG");
    }
    Ok(CompressOutcome {
        bytes,
        input_format,
        output_format,
        original_width: orig_w,
        original_height: orig_h,
        output_width: resized.width,
        output_height: resized.height,
        skipped_no_savings: false,
        note,
    })
}

/// Full compression & conversion pipeline for encoded image bytes.
pub fn compress_bytes(
    input: &[u8],
    file_name_hint: Option<&str>,
    opts: &CompressOptions,
) -> Result<CompressOutcome, ZippixError> {
    Ok(compress_bytes_inner(input, file_name_hint, opts, None)?.0)
}

/// Full compression & conversion pipeline that optionally piggybacks a lightweight UI thumbnail
/// from the already-decoded pixels without re-reading or re-decoding the source file.
pub fn compress_bytes_with_thumbnail(
    input: &[u8],
    file_name_hint: Option<&str>,
    opts: &CompressOptions,
    thumb_max_dim: Option<u32>,
) -> Result<(CompressOutcome, Option<ThumbnailBytes>), ZippixError> {
    compress_bytes_inner(input, file_name_hint, opts, thumb_max_dim)
}

fn compress_bytes_inner(
    input: &[u8],
    file_name_hint: Option<&str>,
    opts: &CompressOptions,
    thumb_max_dim: Option<u32>,
) -> Result<(CompressOutcome, Option<ThumbnailBytes>), ZippixError> {
    let input_format =
        detect_format(input, file_name_hint).ok_or(ZippixError::UnsupportedFormat)?;
    let output_format = opts.target_format.resolve(input_format);
    let anim_kind = detect_animation(input, input_format);

    // Non-GIF animated images (WebP / APNG / AVIF / HEIF sequence):
    // never silently flatten animation when keeping original format without resizing.
    if let Some(kind) = anim_kind {
        if kind != AnimationKind::Gif && output_format == input_format && !opts.resize.is_active() {
            if let CompressionMode::TargetSize { max_bytes } = opts.mode {
                if (input.len() as u64) > max_bytes {
                    return Err(ZippixError::CannotReachTargetSize {
                        smallest_bytes: input.len() as u64,
                        target_bytes: max_bytes,
                    });
                }
            }
            let (orig_w, orig_h) = match input_format {
                ImageFormat::Png => codecs::png::dimensions(input).unwrap_or((0, 0)),
                ImageFormat::Webp => image_webp::WebPDecoder::new(std::io::Cursor::new(input))
                    .map(|d| d.dimensions())
                    .unwrap_or((0, 0)),
                _ => (0, 0),
            };
            let thumbnail = thumb_max_dim.and_then(|dim| {
                if input_format != ImageFormat::Heic
                    && input_format != ImageFormat::Avif
                    && input.len() <= 32 * 1024
                {
                    Some(ThumbnailBytes {
                        bytes: input.to_vec(),
                        mime: input_format.mime_type(),
                    })
                } else {
                    decode_with_icc_for_format(input, input_format, None)
                        .ok()
                        .and_then(|(img, _)| make_thumbnail_jpeg_from_decoded(&img, dim).ok())
                        .map(|bytes| ThumbnailBytes {
                            bytes,
                            mime: "image/jpeg",
                        })
                }
            });
            let (final_w, final_h) = if orig_w == 0 || orig_h == 0 {
                decode_with_icc_for_format(input, input_format, None)
                    .map(|(img, _)| (img.width, img.height))
                    .unwrap_or((0, 0))
            } else {
                (orig_w, orig_h)
            };
            return Ok((
                CompressOutcome {
                    bytes: input.to_vec(),
                    input_format,
                    output_format,
                    original_width: final_w,
                    original_height: final_h,
                    output_width: final_w,
                    output_height: final_h,
                    skipped_no_savings: true,
                    note: Some(format!(
                        "{} kept unchanged (animation re-encoding unsupported)",
                        kind.display_label()
                    )),
                },
                thumbnail,
            ));
        }
    }

    // Special path: SVG -> SVG vector optimization
    if input_format == ImageFormat::Svg && output_format == ImageFormat::Svg {
        let thumbnail = thumb_max_dim.and_then(|dim| {
            if input.len() <= 64 * 1024 {
                Some(ThumbnailBytes {
                    bytes: input.to_vec(),
                    mime: "image/svg+xml",
                })
            } else {
                codecs::svg::render_to_rgba(input, Some(dim), Some(dim))
                    .ok()
                    .and_then(|img| make_thumbnail_jpeg_from_decoded(&img, dim).ok())
                    .map(|bytes| ThumbnailBytes {
                        bytes,
                        mime: "image/jpeg",
                    })
            }
        });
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
        return Ok((
            CompressOutcome {
                bytes: out_bytes,
                input_format,
                output_format,
                original_width: orig_w,
                original_height: orig_h,
                output_width: orig_w,
                output_height: orig_h,
                skipped_no_savings: skipped,
                note: None,
            },
            thumbnail,
        ));
    }

    // Special path: GIF -> GIF preserving animation
    if input_format == ImageFormat::Gif && output_format == ImageFormat::Gif {
        return codecs::gif::compress_animated_with_thumbnail(input, opts, thumb_max_dim);
    }

    // Special path: SVG -> Raster rendered at requested dimensions for crisp vector output
    if input_format == ImageFormat::Svg {
        let base = codecs::svg::render_to_rgba(input, opts.resize.width, opts.resize.height)?;
        let thumbnail = thumb_max_dim.and_then(|dim| {
            if input.len() <= 64 * 1024 {
                Some(ThumbnailBytes {
                    bytes: input.to_vec(),
                    mime: "image/svg+xml",
                })
            } else {
                make_thumbnail_jpeg_from_decoded(&base, dim)
                    .ok()
                    .map(|bytes| ThumbnailBytes {
                        bytes,
                        mime: "image/jpeg",
                    })
            }
        });
        let orig_dims = codecs::svg::svg_dimensions(input).unwrap_or((base.width, base.height));
        let resized = resize::resize_image(&base, &opts.resize)?;
        let bytes = encode_for_mode(&resized, output_format, opts.mode, &EncodeMetadata::default())?;
        let mut note = Some(format!("SVG rasterized to {}", output_format.display_name()));
        if output_format == ImageFormat::Jpeg && resized.has_transparency() {
            append_note(&mut note, "Transparency flattened onto white for JPG");
        }
        return Ok((
            CompressOutcome {
                bytes,
                input_format,
                output_format,
                original_width: orig_dims.0,
                original_height: orig_dims.1,
                output_width: resized.width,
                output_height: resized.height,
                skipped_no_savings: false,
                note,
            },
            thumbnail,
        ));
    }

    // Single-pass EXIF inspection for raster formats (skip GIF)
    let (input_orientation, normalized_exif) = if input_format == ImageFormat::Gif {
        (1, None)
    } else {
        exif::inspect_exif(input, opts.preserve_exif)
    };

    // Fast path: PNG strength 0 without resize -> lossless oxipng directly on original bytes
    // Skip fast path for APNG (oxipng strips animation chunks), Orientation != 1, or (preserve_exif && !preserve_icc)
    let can_use_png_fast_path = input_format == ImageFormat::Png
        && output_format == ImageFormat::Png
        && anim_kind != Some(AnimationKind::Apng)
        && !opts.resize.is_active()
        && matches!(opts.mode, CompressionMode::Strength { value: 0 })
        && input_orientation == 1
        && !(opts.preserve_exif && !opts.preserve_icc);
    if can_use_png_fast_path {
        let thumbnail = if thumb_max_dim.is_some() && input.len() <= 32 * 1024 {
            Some(ThumbnailBytes {
                bytes: input.to_vec(),
                mime: "image/png",
            })
        } else {
            None
        };
        let (orig_w, orig_h) = codecs::png::dimensions(input)?;
        let optimized = codecs::png::optimize_lossless_with_meta(
            input,
            opts.preserve_exif,
            opts.preserve_icc,
        )?;
        let skipped = optimized.len() >= input.len();
        return Ok((
            CompressOutcome {
                bytes: if skipped { input.to_vec() } else { optimized },
                input_format,
                output_format,
                original_width: orig_w,
                original_height: orig_h,
                output_width: orig_w,
                output_height: orig_h,
                skipped_no_savings: skipped,
                note: None,
            },
            thumbnail,
        ));
    }

    // Standard raster pipeline (reuses parsed EXIF orientation & zero-copy resize)
    let (decoded, decoded_icc) =
        decode_with_icc_for_format(input, input_format, Some(input_orientation))?;
    let thumbnail = thumb_max_dim.and_then(|dim| {
        if !matches!(input_format, ImageFormat::Heic | ImageFormat::Avif)
            && input_orientation == 1
            && input.len() <= 32 * 1024
        {
            Some(ThumbnailBytes {
                bytes: input.to_vec(),
                mime: input_format.mime_type(),
            })
        } else {
            make_thumbnail_jpeg_from_decoded(&decoded, dim)
                .ok()
                .map(|bytes| ThumbnailBytes {
                    bytes,
                    mime: "image/jpeg",
                })
        }
    });
    let orig_w = decoded.width;
    let orig_h = decoded.height;
    let resized = resize::resize_image_cow(&decoded, &opts.resize)?;
    let no_resize = orig_w == resized.width && orig_h == resized.height;

    // Non-GIF animated images when resize was configured but resulted in identical dimensions:
    // keep original bytes untouched and emit the unsupported re-encoding notice.
    if let Some(kind) = anim_kind {
        if kind != AnimationKind::Gif && output_format == input_format && no_resize {
            if let CompressionMode::TargetSize { max_bytes } = opts.mode {
                if (input.len() as u64) > max_bytes {
                    return Err(ZippixError::CannotReachTargetSize {
                        smallest_bytes: input.len() as u64,
                        target_bytes: max_bytes,
                    });
                }
            }
            return Ok((
                CompressOutcome {
                    bytes: input.to_vec(),
                    input_format,
                    output_format,
                    original_width: orig_w,
                    original_height: orig_h,
                    output_width: orig_w,
                    output_height: orig_h,
                    skipped_no_savings: true,
                    note: Some(format!(
                        "{} kept unchanged (animation re-encoding unsupported)",
                        kind.display_label()
                    )),
                },
                thumbnail,
            ));
        }
    }

    // Fast-skip target-size compression when original already satisfies max_bytes untouched
    if let CompressionMode::TargetSize { max_bytes } = opts.mode {
        if output_format == input_format
            && no_resize
            && input_orientation == 1
            && (input.len() as u64) <= max_bytes
        {
            return Ok((
                CompressOutcome {
                    bytes: input.to_vec(),
                    input_format,
                    output_format,
                    original_width: orig_w,
                    original_height: orig_h,
                    output_width: orig_w,
                    output_height: orig_h,
                    skipped_no_savings: true,
                    note: None,
                },
                thumbnail,
            ));
        }
    }

    let meta = EncodeMetadata {
        exif: if opts.preserve_exif {
            normalized_exif
        } else {
            None
        },
        icc_profile: if opts.preserve_icc {
            decoded_icc
        } else {
            None
        },
    };

    let mut note = None;
    if let Some(kind) = anim_kind {
        if output_format != input_format {
            append_note(
                &mut note,
                format!(
                    "{} first frame converted to {}",
                    kind.display_label(),
                    output_format.display_name()
                ),
            );
        } else if kind != AnimationKind::Gif && !no_resize {
            append_note(
                &mut note,
                format!("{} resized to first frame only", kind.display_label()),
            );
        }
    }
    if output_format == ImageFormat::Jpeg && resized.has_transparency() {
        append_note(&mut note, "Transparency flattened onto white for JPG");
    }

    let encoded = encode_for_mode(&resized, output_format, opts.mode, &meta)?;

    // Anti-regression guard: never enlarge file when keeping original format, dimensions & orientation
    let skipped_no_savings = output_format == input_format
        && no_resize
        && input_orientation == 1
        && encoded.len() >= input.len();
    let final_bytes = if skipped_no_savings {
        input.to_vec()
    } else {
        encoded
    };

    Ok((
        CompressOutcome {
            bytes: final_bytes,
            input_format,
            output_format,
            original_width: orig_w,
            original_height: orig_h,
            output_width: resized.width,
            output_height: resized.height,
            skipped_no_savings,
            note,
        },
        thumbnail,
    ))
}

fn encode_for_mode(
    img: &DecodedImage,
    target: ImageFormat,
    mode: CompressionMode,
    meta: &EncodeMetadata,
) -> Result<Vec<u8>, ZippixError> {
    match mode {
        CompressionMode::Strength { value } => {
            encode_with_strength(img, target, value.min(10), meta)
        }
        CompressionMode::TargetSize { max_bytes } => {
            encode_target_size(img, target, max_bytes, meta)
        }
    }
}

fn encode_with_strength(
    img: &DecodedImage,
    target: ImageFormat,
    strength: u8,
    meta: &EncodeMetadata,
) -> Result<Vec<u8>, ZippixError> {
    match target {
        ImageFormat::Jpeg => {
            codecs::jpeg::encode_with_meta(img, strength_to_quality(strength), meta)
        }
        ImageFormat::Png => codecs::png::encode_with_strength_and_meta(img, strength, meta),
        ImageFormat::Webp => {
            if strength == 0 {
                codecs::webp::encode_lossless_with_meta(img, meta)
            } else {
                codecs::webp::encode_lossy_with_meta(img, strength_to_quality(strength), meta)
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
            codecs::avif::encode_with_meta(img, quality, speed, meta)
        }
        ImageFormat::Heic => {
            codecs::heic::encode_with_meta(img, strength_to_quality(strength), meta)
        }
        ImageFormat::Gif => codecs::gif::encode_single_frame(img, strength),
        ImageFormat::Svg => Err(ZippixError::Encode(
            "Cannot convert raster image to vector SVG".into(),
        )),
    }
}

fn encode_at_quality(
    img: &DecodedImage,
    target: ImageFormat,
    quality: u8,
    meta: &EncodeMetadata,
) -> Result<Vec<u8>, ZippixError> {
    let q = quality.clamp(5, 98);
    match target {
        ImageFormat::Jpeg => codecs::jpeg::encode_with_meta(img, q, meta),
        ImageFormat::Webp => codecs::webp::encode_lossy_with_meta(img, q, meta),
        ImageFormat::Avif => codecs::avif::encode_with_meta(img, q as f32, 7, meta),
        ImageFormat::Heic => codecs::heic::encode_with_meta(img, q, meta),
        ImageFormat::Png => {
            let min_q = q.saturating_sub(25);
            codecs::png::encode_quantized_probe_with_meta(img, min_q, q, meta)
        }
        ImageFormat::Gif => {
            let strength = ((100u8.saturating_sub(q)) / 9).clamp(1, 10);
            codecs::gif::encode_single_frame(img, strength)
        }
        ImageFormat::Svg => Err(ZippixError::Encode(
            "Cannot convert raster image to vector SVG".into(),
        )),
    }
}

/// Binary search up to 6 iterations to find highest quality fitting `<= max_bytes`.
fn encode_target_size(
    img: &DecodedImage,
    target: ImageFormat,
    max_bytes: u64,
    meta: &EncodeMetadata,
) -> Result<Vec<u8>, ZippixError> {
    if max_bytes == 0 {
        return Err(ZippixError::InvalidOptions(
            "Target size must be greater than 0".into(),
        ));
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
        let data = encode_at_quality(img, target, mid, meta)?;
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
        let finalized = if target == ImageFormat::Png {
            codecs::png::finalize_indexed_png(found)
        } else {
            found
        };
        return Ok(finalized);
    }

    // Try absolute minimum quality once if we didn't test q=5
    let raw_min_data = encode_at_quality(img, target, 5, meta)?;
    let min_data = if target == ImageFormat::Png {
        codecs::png::finalize_indexed_png(raw_min_data)
    } else {
        raw_min_data
    };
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
