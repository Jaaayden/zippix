use mozjpeg_rs::{Encoder, Preset, Subsampling};
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::{JpegDecoder, JpegScale};

use crate::metadata::EncodeMetadata;
use crate::{DecodedImage, ZippixError};

/// JPEG APP1 segment allows up to 65,533 bytes total, minus 6 bytes for `"Exif\0\0"`.
const MAX_JPEG_EXIF_BYTES: usize = 65_527;

pub fn decode(input: &[u8]) -> Result<DecodedImage, ZippixError> {
    Ok(decode_with_icc(input)?.0)
}

pub fn decode_with_icc(input: &[u8]) -> Result<(DecodedImage, Option<Vec<u8>>), ZippixError> {
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGBA)
        .set_max_width(65_535)
        .set_max_height(65_535);
    let mut decoder = JpegDecoder::new_with_options(std::io::Cursor::new(input), options);
    let pixels = decoder
        .decode()
        .map_err(|e| ZippixError::Decode(format!("JPEG decode failed: {e}")))?;
    let info = decoder
        .info()
        .ok_or_else(|| ZippixError::Decode("JPEG missing dimension info".into()))?;
    let icc = decoder.icc_profile().filter(|b| !b.is_empty());
    Ok((
        DecodedImage {
            width: info.width as u32,
            height: info.height as u32,
            rgba: pixels,
        },
        icc,
    ))
}

/// Quickly parse JPEG headers and return `(width, height)` without decoding pixel data.
pub(crate) fn probe_dimensions(input: &[u8]) -> Option<(usize, usize)> {
    let options = DecoderOptions::default()
        .set_max_width(65_535)
        .set_max_height(65_535);
    let mut decoder = JpegDecoder::new_with_options(std::io::Cursor::new(input), options);
    decoder.decode_headers().ok()?;
    decoder.dimensions()
}

/// Decode a JPEG at reduced DCT scale (`1/8`, `1/4`, or `1/2`) when possible to drastically
/// speed up thumbnail generation on platforms without native OS thumbnailers.
pub fn decode_scaled_for_thumbnail(input: &[u8], max_dim: u32) -> Result<DecodedImage, ZippixError> {
    let base_options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGBA)
        .set_max_width(65_535)
        .set_max_height(65_535);
    let mut probe = JpegDecoder::new_with_options(std::io::Cursor::new(input), base_options);
    let Some((coded_w, coded_h)) = probe.decode_headers().ok().and_then(|()| probe.dimensions())
    else {
        return decode(input);
    };
    if coded_w == 0 || coded_h == 0 {
        return decode(input);
    }

    let dim = max_dim.clamp(32, 256);
    let long_side = coded_w.max(coded_h) as u32;
    let scale = if long_side >= dim * 8 {
        Some(JpegScale::Eighth)
    } else if long_side >= dim * 4 {
        Some(JpegScale::Quarter)
    } else if long_side >= dim * 2 {
        Some(JpegScale::Half)
    } else {
        None
    };

    let Some(scale) = scale else {
        return decode(input);
    };

    let scaled_options = base_options.jpeg_set_scale(scale);
    let mut decoder = JpegDecoder::new_with_options(std::io::Cursor::new(input), scaled_options);
    let Ok(pixels) = decoder.decode() else {
        return decode(input);
    };
    let Some((sw, sh)) = decoder.output_dimensions() else {
        return decode(input);
    };
    if sw == 0 || sh == 0 {
        return decode(input);
    }

    Ok(DecodedImage {
        width: sw as u32,
        height: sh as u32,
        rgba: pixels,
    })
}

pub fn encode(img: &DecodedImage, quality: u8) -> Result<Vec<u8>, ZippixError> {
    encode_with_meta(img, quality, &EncodeMetadata::default())
}

/// Fast baseline JPEG encoder optimized for lightweight UI thumbnails (no progressive/trellis/Huffman opt).
pub fn encode_fast_thumbnail(img: &DecodedImage, quality: u8) -> Result<Vec<u8>, ZippixError> {
    encode_fast_thumbnail_rgba(&img.rgba, img.width, img.height, quality)
}

/// Zero-copy-input fast baseline JPEG encoder for raw straight-alpha RGBA8 slices.
pub fn encode_fast_thumbnail_rgba(
    rgba: &[u8],
    width: u32,
    height: u32,
    quality: u8,
) -> Result<Vec<u8>, ZippixError> {
    let q = quality.clamp(5, 100);
    let rgb = crate::rgba_to_rgb_on_white(rgba, width, height);
    Encoder::new(Preset::BaselineFastest)
        .quality(q)
        .subsampling(Subsampling::S420)
        .encode_rgb(&rgb, width, height)
        .map_err(|e| ZippixError::Encode(format!("JPEG thumbnail encode failed: {e}")))
}

pub fn encode_with_meta(
    img: &DecodedImage,
    quality: u8,
    meta: &EncodeMetadata,
) -> Result<Vec<u8>, ZippixError> {
    let q = quality.clamp(5, 100);
    let rgb = img.to_rgb_on_white();
    let subsampling = if q >= 92 {
        Subsampling::S444
    } else {
        Subsampling::S420
    };
    let mut encoder = Encoder::new(Preset::ProgressiveSmallest)
        .quality(q)
        .subsampling(subsampling)
        .optimize_huffman(true);

    if let Some(icc) = meta.icc_profile.as_ref().filter(|b| !b.is_empty()) {
        encoder = encoder.icc_profile(icc.clone());
    }
    if let Some(exif) = meta
        .exif
        .as_ref()
        .filter(|b| !b.is_empty() && b.len() <= MAX_JPEG_EXIF_BYTES)
    {
        encoder = encoder.exif_data(exif.clone());
    }

    encoder
        .encode_rgb(&rgb, img.width, img.height)
        .map_err(|e| ZippixError::Encode(format!("JPEG encode failed: {e}")))
}
