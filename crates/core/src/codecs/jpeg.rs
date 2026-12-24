use mozjpeg_rs::{Encoder, Preset, Subsampling};
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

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

pub fn encode(img: &DecodedImage, quality: u8) -> Result<Vec<u8>, ZippixError> {
    encode_with_meta(img, quality, &EncodeMetadata::default())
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
