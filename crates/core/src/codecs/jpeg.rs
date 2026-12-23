use mozjpeg_rs::{Encoder, Preset, Subsampling};
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

use crate::{DecodedImage, ZippixError};

pub fn decode(input: &[u8]) -> Result<DecodedImage, ZippixError> {
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGBA)
        .set_max_width(65_535)
        .set_max_height(65_535);
    let mut decoder = JpegDecoder::new_with_options(std::io::Cursor::new(input), options);
    let pixels = decoder
        .decode()
        .map_err(|e| ZippixError::Decode(format!("JPEG 解码失败：{e}")))?;
    let info = decoder
        .info()
        .ok_or_else(|| ZippixError::Decode("JPEG 缺少尺寸信息".into()))?;
    Ok(DecodedImage {
        width: info.width as u32,
        height: info.height as u32,
        rgba: pixels,
    })
}

pub fn encode(img: &DecodedImage, quality: u8) -> Result<Vec<u8>, ZippixError> {
    let q = quality.clamp(5, 100);
    let rgb = img.to_rgb_on_white();
    let subsampling = if q >= 92 {
        Subsampling::S444
    } else {
        Subsampling::S420
    };
    Encoder::new(Preset::ProgressiveSmallest)
        .quality(q)
        .subsampling(subsampling)
        .optimize_huffman(true)
        .encode_rgb(&rgb, img.width, img.height)
        .map_err(|e| ZippixError::Encode(format!("JPEG 编码失败：{e}")))
}
