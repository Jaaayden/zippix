use js_sys::{Object, Reflect, Uint8Array};
use wasm_bindgen::prelude::*;
use zippix_core::{
    compress_bytes, compress_rgba, decode_and_resize, CompressOptions, DecodedImage, ImageFormat,
    ResizeOptions,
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
        .map_err(|e| js_err(format!("压缩参数解析失败：{e}")))?;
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
        .map_err(|e| js_err(format!("缩放参数解析失败：{e}")))?;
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
        .map_err(|e| js_err(format!("压缩参数解析失败：{e}")))?;
    let expected = (width as usize) * (height as usize) * 4;
    if rgba.len() != expected {
        return Err(js_err("RGBA 缓冲长度与尺寸不匹配"));
    }
    let fmt = ImageFormat::from_extension(input_format).unwrap_or(ImageFormat::Png);
    let img = DecodedImage {
        width,
        height,
        rgba: rgba.to_vec(),
    };
    let outcome = compress_rgba(&img, fmt, &opts).map_err(js_err)?;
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
        .map_err(|e| js_err(format!("缩放参数解析失败：{e}")))?;
    let expected = (width as usize) * (height as usize) * 4;
    if rgba.len() != expected {
        return Err(js_err("RGBA 缓冲长度与尺寸不匹配"));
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
