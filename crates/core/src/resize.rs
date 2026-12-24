use std::borrow::Cow;

use fast_image_resize as fir;
use fir::images::{Image, ImageRef};
use fir::{CropBox, FilterType, PixelType, ResizeAlg, ResizeOptions as FirResizeOptions, Resizer};

use crate::{DecodedImage, ResizeMode, ResizeOptions, ZippixError};

/// Compute target output dimensions without resizing yet (useful for SVG rendering).
pub fn compute_target_dimensions(
    src_w: u32,
    src_h: u32,
    opts: &ResizeOptions,
) -> (u32, u32) {
    let tw = opts.width.filter(|&v| v > 0);
    let th = opts.height.filter(|&v| v > 0);

    match (tw, th) {
        (None, None) => (src_w, src_h),
        (Some(w), None) => {
            let h = ((src_h as f64) * (w as f64) / (src_w.max(1) as f64))
                .round()
                .max(1.0) as u32;
            (w, h)
        }
        (None, Some(h)) => {
            let w = ((src_w as f64) * (h as f64) / (src_h.max(1) as f64))
                .round()
                .max(1.0) as u32;
            (w, h)
        }
        (Some(w), Some(h)) => {
            if opts.keep_aspect_ratio || opts.mode == ResizeMode::Contain {
                let scale = (w as f64 / src_w.max(1) as f64).min(h as f64 / src_h.max(1) as f64);
                let nw = (src_w as f64 * scale).round().max(1.0) as u32;
                let nh = (src_h as f64 * scale).round().max(1.0) as u32;
                (nw, nh)
            } else {
                (w, h)
            }
        }
    }
}

pub fn resize_image(img: &DecodedImage, opts: &ResizeOptions) -> Result<DecodedImage, ZippixError> {
    resize_image_cow(img, opts).map(Cow::into_owned)
}

/// Zero-copy resize returning `Cow::Borrowed` when no resizing is needed.
pub fn resize_image_cow<'a>(
    img: &'a DecodedImage,
    opts: &ResizeOptions,
) -> Result<Cow<'a, DecodedImage>, ZippixError> {
    resize_with_filter_cow(img, opts, FilterType::Lanczos3)
}

/// Fast bilinear resize optimized for lightweight UI thumbnails.
pub fn resize_image_fast(
    img: &DecodedImage,
    opts: &ResizeOptions,
) -> Result<DecodedImage, ZippixError> {
    resize_with_filter_cow(img, opts, FilterType::Bilinear).map(Cow::into_owned)
}

/// Zero-copy fast bilinear resize from a raw straight-alpha RGBA8 slice.
pub fn resize_rgba_fast(
    rgba: &[u8],
    src_w: u32,
    src_h: u32,
    opts: &ResizeOptions,
) -> Result<DecodedImage, ZippixError> {
    let (dst_w, dst_h) = compute_target_dimensions(src_w, src_h, opts);
    if !opts.is_active() || (dst_w == src_w && dst_h == src_h) {
        return Ok(DecodedImage {
            width: src_w,
            height: src_h,
            rgba: rgba.to_vec(),
        });
    }
    resize_slice_with_filter(rgba, src_w, src_h, dst_w, dst_h, opts, FilterType::Bilinear)
}

fn resize_with_filter_cow<'a>(
    img: &'a DecodedImage,
    opts: &ResizeOptions,
    filter: FilterType,
) -> Result<Cow<'a, DecodedImage>, ZippixError> {
    if !opts.is_active() {
        return Ok(Cow::Borrowed(img));
    }
    let src_w = img.width;
    let src_h = img.height;
    let (dst_w, dst_h) = compute_target_dimensions(src_w, src_h, opts);
    if dst_w == src_w && dst_h == src_h {
        return Ok(Cow::Borrowed(img));
    }

    resize_slice_with_filter(&img.rgba, src_w, src_h, dst_w, dst_h, opts, filter).map(Cow::Owned)
}

fn resize_slice_with_filter(
    rgba: &[u8],
    src_w: u32,
    src_h: u32,
    dst_w: u32,
    dst_h: u32,
    opts: &ResizeOptions,
    filter: FilterType,
) -> Result<DecodedImage, ZippixError> {
    let src_image = ImageRef::new(src_w, src_h, rgba, PixelType::U8x4)
        .map_err(|e| ZippixError::Resize(e.to_string()))?;
    let mut dst_image = Image::new(dst_w, dst_h, PixelType::U8x4);

    let mut fir_opts = FirResizeOptions::new().resize_alg(ResizeAlg::Convolution(filter));

    if !opts.keep_aspect_ratio && opts.mode == ResizeMode::Crop {
        // Compute centered crop box matching target aspect ratio
        let src_ratio = src_w as f64 / src_h.max(1) as f64;
        let dst_ratio = dst_w as f64 / dst_h.max(1) as f64;
        let crop_box = if src_ratio > dst_ratio {
            let cw = src_h as f64 * dst_ratio;
            let left = (src_w as f64 - cw) / 2.0;
            CropBox {
                left,
                top: 0.0,
                width: cw,
                height: src_h as f64,
            }
        } else {
            let ch = src_w as f64 / dst_ratio;
            let top = (src_h as f64 - ch) / 2.0;
            CropBox {
                left: 0.0,
                top,
                width: src_w as f64,
                height: ch,
            }
        };
        fir_opts = fir_opts.crop(crop_box.left, crop_box.top, crop_box.width, crop_box.height);
    }

    let mut resizer = Resizer::new();
    resizer
        .resize(&src_image, &mut dst_image, Some(&fir_opts))
        .map_err(|e| ZippixError::Resize(e.to_string()))?;

    Ok(DecodedImage {
        width: dst_w,
        height: dst_h,
        rgba: dst_image.into_vec(),
    })
}
