use js_sys::{Object, Reflect, Uint8Array};
use wasm_bindgen::prelude::*;
use zippix_core::{
    compress_bytes, compress_rgba_with_meta, decode_and_resize, detect_animation, detect_format,
    exif, metadata, CompressOptions, DecodedImage, EncodeMetadata, ImageFormat, ResizeOptions,
};

fn js_err(msg: impl ToString) -> JsValue {
    JsValue::from_str(&msg.to_string())
}

fn outcome_to_js(outcome: zippix_core::CompressOutcome) -> Result<JsValue, JsValue> {
    let obj = Object::new();
    let bytes = Uint8Array::from(outcome.bytes.as_slice());
    Reflect::set(&obj, &JsValue::from_str("bytes"), &bytes)?;
    Reflect::set(
        &obj,
        &JsValue::from_str("inputFormat"),
        &JsValue::from_str(match outcome.input_format {
            ImageFormat::Jpeg => "jpeg",
            ImageFormat::Png => "png",
            ImageFormat::Webp => "webp",
            ImageFormat::Avif => "avif",
            ImageFormat::Gif => "gif",
            ImageFormat::Svg => "svg",
            ImageFormat::Heic => "heic",
        }),
    )?;
    Reflect::set(
        &obj,
        &JsValue::from_str("outputFormat"),
        &JsValue::from_str(match outcome.output_format {
            ImageFormat::Jpeg => "jpeg",
            ImageFormat::Png => "png",
            ImageFormat::Webp => "webp",
            ImageFormat::Avif => "avif",
            ImageFormat::Gif => "gif",
            ImageFormat::Svg => "svg",
            ImageFormat::Heic => "heic",
        }),
    )?;
    Reflect::set(
        &obj,
        &JsValue::from_str("originalWidth"),
        &JsValue::from_f64(outcome.original_width as f64),
    )?;
    Reflect::set(
        &obj,
        &JsValue::from_str("originalHeight"),
        &JsValue::from_f64(outcome.original_height as f64),
    )?;
    Reflect::set(
        &obj,
        &JsValue::from_str("outputWidth"),
        &JsValue::from_f64(outcome.output_width as f64),
    )?;
    Reflect::set(
        &obj,
        &JsValue::from_str("outputHeight"),
        &JsValue::from_f64(outcome.output_height as f64),
    )?;
    Reflect::set(
        &obj,
        &JsValue::from_str("skippedNoSavings"),
        &JsValue::from_bool(outcome.skipped_no_savings),
    )?;
    match outcome.note {
        Some(note) => Reflect::set(&obj, &JsValue::from_str("note"), &JsValue::from_str(&note))?,
        None => Reflect::set(&obj, &JsValue::from_str("note"), &JsValue::NULL)?,
    };
    Ok(obj.into())
}

#[wasm_bindgen]
pub fn compress_bytes_wasm(
    input: &[u8],
    file_name: &str,
    options_json: &str,
) -> Result<JsValue, JsValue> {
    let opts: CompressOptions = serde_json::from_str(options_json)
        .map_err(|e| js_err(format!("Failed to parse compression options: {e}")))?;
    let outcome = compress_bytes(input, Some(file_name), &opts).map_err(js_err)?;
    outcome_to_js(outcome)
}

#[wasm_bindgen]
pub fn decode_and_resize_rgba(
    input: &[u8],
    file_name: &str,
    resize_json: &str,
) -> Result<JsValue, JsValue> {
    let resize: ResizeOptions = serde_json::from_str(resize_json)
        .map_err(|e| js_err(format!("Failed to parse resize options: {e}")))?;
    let (img, fmt, ow, oh) = decode_and_resize(input, Some(file_name), &resize).map_err(js_err)?;

    let obj = Object::new();
    let rgba = Uint8Array::from(img.rgba.as_slice());
    Reflect::set(&obj, &JsValue::from_str("rgba"), &rgba)?;
    Reflect::set(
        &obj,
        &JsValue::from_str("inputFormat"),
        &JsValue::from_str(match fmt {
            ImageFormat::Jpeg => "jpeg",
            ImageFormat::Png => "png",
            ImageFormat::Webp => "webp",
            ImageFormat::Avif => "avif",
            ImageFormat::Gif => "gif",
            ImageFormat::Svg => "svg",
            ImageFormat::Heic => "heic",
        }),
    )?;
    Reflect::set(
        &obj,
        &JsValue::from_str("originalWidth"),
        &JsValue::from_f64(ow as f64),
    )?;
    Reflect::set(
        &obj,
        &JsValue::from_str("originalHeight"),
        &JsValue::from_f64(oh as f64),
    )?;
    Reflect::set(
        &obj,
        &JsValue::from_str("outputWidth"),
        &JsValue::from_f64(img.width as f64),
    )?;
    Reflect::set(
        &obj,
        &JsValue::from_str("outputHeight"),
        &JsValue::from_f64(img.height as f64),
    )?;
    Ok(obj.into())
}

#[wasm_bindgen]
pub fn compress_rgba_wasm(
    rgba: &[u8],
    width: u32,
    height: u32,
    input_format: &str,
    options_json: &str,
) -> Result<JsValue, JsValue> {
    let opts: CompressOptions = serde_json::from_str(options_json)
        .map_err(|e| js_err(format!("Failed to parse compression options: {e}")))?;
    let expected = (width as usize) * (height as usize) * 4;
    if rgba.len() != expected {
        return Err(js_err("RGBA buffer length does not match dimensions"));
    }
    let fmt = ImageFormat::from_extension(input_format).unwrap_or(ImageFormat::Png);
    let img = DecodedImage {
        width,
        height,
        rgba: rgba.to_vec(),
    };
    let outcome = compress_rgba_with_meta(&img, fmt, &opts, &EncodeMetadata::default()).map_err(js_err)?;
    outcome_to_js(outcome)
}

#[wasm_bindgen]
pub fn compress_rgba_with_source_wasm(
    rgba: &[u8],
    width: u32,
    height: u32,
    input_format: &str,
    original_input: &[u8],
    preserve_source_icc: bool,
    options_json: &str,
) -> Result<JsValue, JsValue> {
    let opts: CompressOptions = serde_json::from_str(options_json)
        .map_err(|e| js_err(format!("Failed to parse compression options: {e}")))?;
    let expected = (width as usize) * (height as usize) * 4;
    if rgba.len() != expected {
        return Err(js_err("RGBA buffer length does not match dimensions"));
    }
    let fmt = ImageFormat::from_extension(input_format).unwrap_or(ImageFormat::Png);
    let img = DecodedImage {
        width,
        height,
        rgba: rgba.to_vec(),
    };
    let meta = EncodeMetadata {
        exif: if opts.preserve_exif {
            exif::extract_normalized_exif(original_input)
        } else {
            None
        },
        icc_profile: if opts.preserve_icc && preserve_source_icc {
            metadata::extract_icc_profile(original_input, None)
        } else {
            None
        },
    };
    let outcome = compress_rgba_with_meta(&img, fmt, &opts, &meta).map_err(js_err)?;
    outcome_to_js(outcome)
}

#[wasm_bindgen]
pub fn resize_rgba_wasm(
    rgba: &[u8],
    width: u32,
    height: u32,
    resize_json: &str,
) -> Result<JsValue, JsValue> {
    let resize: ResizeOptions = serde_json::from_str(resize_json)
        .map_err(|e| js_err(format!("Failed to parse resize options: {e}")))?;
    let expected = (width as usize) * (height as usize) * 4;
    if rgba.len() != expected {
        return Err(js_err("RGBA buffer length does not match dimensions"));
    }
    let img = DecodedImage {
        width,
        height,
        rgba: rgba.to_vec(),
    };
    let resized = zippix_core::resize::resize_image(&img, &resize).map_err(js_err)?;

    let obj = Object::new();
    let out_rgba = Uint8Array::from(resized.rgba.as_slice());
    Reflect::set(&obj, &JsValue::from_str("rgba"), &out_rgba)?;
    Reflect::set(
        &obj,
        &JsValue::from_str("width"),
        &JsValue::from_f64(resized.width as f64),
    )?;
    Reflect::set(
        &obj,
        &JsValue::from_str("height"),
        &JsValue::from_f64(resized.height as f64),
    )?;
    Ok(obj.into())
}

#[wasm_bindgen]
pub fn detect_animation_wasm(input: &[u8], file_name: &str) -> JsValue {
    let Some(format) = detect_format(input, Some(file_name)) else {
        return JsValue::NULL;
    };
    match detect_animation(input, format) {
        Some(kind) => JsValue::from_str(kind.as_str()),
        None => JsValue::NULL,
    }
}

#[wasm_bindgen]
pub fn inject_webp_metadata_wasm(
    webp_bytes: &[u8],
    original_input: &[u8],
    width: u32,
    height: u32,
    options_json: &str,
) -> Result<Uint8Array, JsValue> {
    let opts: CompressOptions = serde_json::from_str(options_json)
        .map_err(|e| js_err(format!("Failed to parse compression options: {e}")))?;
    let meta = EncodeMetadata {
        exif: if opts.preserve_exif {
            exif::extract_normalized_exif(original_input)
        } else {
            None
        },
        icc_profile: if opts.preserve_icc {
            metadata::extract_icc_profile(original_input, None)
        } else {
            None
        },
    };
    let out = zippix_core::codecs::webp::inject_metadata(webp_bytes, width, height, false, &meta);
    Ok(Uint8Array::from(out.as_slice()))
}
