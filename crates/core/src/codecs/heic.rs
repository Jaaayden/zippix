#[cfg(not(all(target_os = "macos", feature = "native-heic-macos")))]
use crate::{DecodedImage, ZippixError};

pub fn capabilities() -> (bool, bool) {
    #[cfg(all(target_os = "macos", feature = "native-heic-macos"))]
    {
        (true, true)
    }
    #[cfg(all(not(target_os = "macos"), feature = "heic-libheif"))]
    {
        return macos_unused_libheif_caps();
    }
    #[cfg(not(any(
        all(target_os = "macos", feature = "native-heic-macos"),
        all(not(target_os = "macos"), feature = "heic-libheif")
    )))]
    {
        (false, false)
    }
}

#[cfg(all(not(target_os = "macos"), feature = "heic-libheif"))]
fn macos_unused_libheif_caps() -> (bool, bool) {
    use libheif_rs::{CompressionFormat, LibHeif};
    let lib = LibHeif::new();
    let has_dec = !lib
        .decoder_descriptors(1, Some(CompressionFormat::Hevc))
        .is_empty();
    // Non-macOS currently supports HEIC decoding only (Scheme A).
    (has_dec, false)
}

#[cfg(all(target_os = "macos", feature = "native-heic-macos"))]
pub use macos_imageio::{decode, encode};

#[cfg(all(not(target_os = "macos"), feature = "heic-libheif"))]
pub fn decode(input: &[u8]) -> Result<DecodedImage, ZippixError> {
    use libheif_rs::{ColorSpace, HeifContext, LibHeif, RgbChroma};
    let lib = LibHeif::new();
    let ctx = HeifContext::read_from_bytes(input)
        .map_err(|e| ZippixError::Decode(format!("HEIC 解析失败：{e}")))?;
    let handle = ctx
        .primary_image_handle()
        .map_err(|e| ZippixError::Decode(format!("HEIC 读取主图失败：{e}")))?;
    let image = lib
        .decode(&handle, ColorSpace::Rgb(RgbChroma::Rgba), None)
        .map_err(|e| ZippixError::Decode(format!("HEIC 解码失败：{e}")))?;
    let plane = image
        .planes()
        .interleaved
        .ok_or_else(|| ZippixError::Decode("HEIC 缺少交错 RGBA 平面".into()))?;
    let width = plane.width;
    let height = plane.height;
    let stride = plane.stride;
    let mut rgba = Vec::with_capacity((width as usize) * (height as usize) * 4);
    for y in 0..height as usize {
        let row_start = y * stride;
        let row_end = row_start + (width as usize) * 4;
        rgba.extend_from_slice(&plane.data[row_start..row_end]);
    }
    Ok(DecodedImage {
        width,
        height,
        rgba,
    })
}

#[cfg(all(not(target_os = "macos"), feature = "heic-libheif"))]
pub fn encode(_img: &DecodedImage, _quality: u8) -> Result<Vec<u8>, ZippixError> {
    Err(ZippixError::PlatformUnsupported(
        "当前平台未内置 HEIC 编码器，请选择 WebP / JPG / PNG / AVIF".into(),
    ))
}

#[cfg(not(any(
    all(target_os = "macos", feature = "native-heic-macos"),
    all(not(target_os = "macos"), feature = "heic-libheif")
)))]
pub fn decode(_input: &[u8]) -> Result<DecodedImage, ZippixError> {
    Err(ZippixError::PlatformUnsupported("HEIC 解码".into()))
}

#[cfg(not(any(
    all(target_os = "macos", feature = "native-heic-macos"),
    all(not(target_os = "macos"), feature = "heic-libheif")
)))]
pub fn encode(_img: &DecodedImage, _quality: u8) -> Result<Vec<u8>, ZippixError> {
    Err(ZippixError::PlatformUnsupported("HEIC 编码".into()))
}

#[cfg(all(target_os = "macos", feature = "native-heic-macos"))]
mod macos_imageio {
    use std::ffi::c_void;
    use std::ptr;

    use crate::{DecodedImage, ZippixError};

    type CFTypeRef = *const c_void;
    type CFDataRef = *const c_void;
    type CFMutableDataRef = *mut c_void;
    type CFStringRef = *const c_void;
    type CFDictionaryRef = *const c_void;
    type CFNumberRef = *const c_void;
    type CFAllocatorRef = *const c_void;
    type CGImageSourceRef = *const c_void;
    type CGImageDestinationRef = *mut c_void;
    type CGImageRef = *const c_void;
    type CGColorSpaceRef = *const c_void;
    type CGContextRef = *mut c_void;
    type CGDataProviderRef = *const c_void;

    const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
    const K_CF_NUMBER_FLOAT64_TYPE: isize = 6;
    const K_CF_NUMBER_SINT32_TYPE: isize = 3;
    const K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST: u32 = 1;
    const K_CG_BITMAP_BYTE_ORDER_32_BIG: u32 = 4 << 12;
    const K_CG_RENDERING_INTENT_DEFAULT: i32 = 0;

    #[repr(C)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[repr(C)]
    struct CGSize {
        width: f64,
        height: f64,
    }

    #[repr(C)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFTypeDictionaryKeyCallBacks: c_void;
        static kCFTypeDictionaryValueCallBacks: c_void;
        fn CFRelease(cf: CFTypeRef);
        fn CFDataCreate(allocator: CFAllocatorRef, bytes: *const u8, length: isize) -> CFDataRef;
        fn CFDataCreateMutable(allocator: CFAllocatorRef, capacity: isize) -> CFMutableDataRef;
        fn CFDataGetLength(data: CFDataRef) -> isize;
        fn CFDataGetBytePtr(data: CFDataRef) -> *const u8;
        fn CFStringCreateWithCString(
            alloc: CFAllocatorRef,
            c_str: *const i8,
            encoding: u32,
        ) -> CFStringRef;
        fn CFNumberCreate(
            allocator: CFAllocatorRef,
            the_type: isize,
            value_ptr: *const c_void,
        ) -> CFNumberRef;
        fn CFNumberGetValue(number: CFNumberRef, the_type: isize, value_ptr: *mut c_void) -> bool;
        fn CFDictionaryCreate(
            allocator: CFAllocatorRef,
            keys: *const *const c_void,
            values: *const *const c_void,
            num_values: isize,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> CFDictionaryRef;
        fn CFDictionaryGetValue(dict: CFDictionaryRef, key: *const c_void) -> *const c_void;
    }

    #[link(name = "ImageIO", kind = "framework")]
    extern "C" {
        static kCGImageDestinationLossyCompressionQuality: CFStringRef;
        static kCGImagePropertyOrientation: CFStringRef;
        fn CGImageSourceCreateWithData(data: CFDataRef, options: CFDictionaryRef) -> CGImageSourceRef;
        fn CGImageSourceCreateImageAtIndex(
            isrc: CGImageSourceRef,
            index: usize,
            options: CFDictionaryRef,
        ) -> CGImageRef;
        fn CGImageSourceCopyPropertiesAtIndex(
            isrc: CGImageSourceRef,
            index: usize,
            options: CFDictionaryRef,
        ) -> CFDictionaryRef;
        fn CGImageDestinationCreateWithData(
            data: CFMutableDataRef,
            type_id: CFStringRef,
            count: usize,
            options: CFDictionaryRef,
        ) -> CGImageDestinationRef;
        fn CGImageDestinationAddImage(
            idst: CGImageDestinationRef,
            image: CGImageRef,
            properties: CFDictionaryRef,
        );
        fn CGImageDestinationFinalize(idst: CGImageDestinationRef) -> bool;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        static kCGColorSpaceSRGB: CFStringRef;
        fn CGColorSpaceCreateWithName(name: CFStringRef) -> CGColorSpaceRef;
        fn CGColorSpaceCreateDeviceRGB() -> CGColorSpaceRef;
        fn CGColorSpaceRelease(space: CGColorSpaceRef);
        fn CGImageGetWidth(image: CGImageRef) -> usize;
        fn CGImageGetHeight(image: CGImageRef) -> usize;
        fn CGImageRelease(image: CGImageRef);
        fn CGDataProviderCreateWithData(
            info: *mut c_void,
            data: *const c_void,
            size: usize,
            release_data: Option<extern "C" fn(*mut c_void, *const c_void, usize)>,
        ) -> CGDataProviderRef;
        fn CGDataProviderRelease(provider: CGDataProviderRef);
        fn CGImageCreate(
            width: usize,
            height: usize,
            bits_per_component: usize,
            bits_per_pixel: usize,
            bytes_per_row: usize,
            space: CGColorSpaceRef,
            bitmap_info: u32,
            provider: CGDataProviderRef,
            decode: *const f64,
            should_interpolate: bool,
            intent: i32,
        ) -> CGImageRef;
        fn CGBitmapContextCreate(
            data: *mut c_void,
            width: usize,
            height: usize,
            bits_per_component: usize,
            bytes_per_row: usize,
            space: CGColorSpaceRef,
            bitmap_info: u32,
        ) -> CGContextRef;
        fn CGContextDrawImage(ctx: CGContextRef, rect: CGRect, image: CGImageRef);
        fn CGContextRelease(ctx: CGContextRef);
    }

    struct ScopedCf(CFTypeRef);
    impl Drop for ScopedCf {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CFRelease(self.0) };
            }
        }
    }

    pub fn decode(input: &[u8]) -> Result<DecodedImage, ZippixError> {
        unsafe {
            let cf_data = CFDataCreate(ptr::null(), input.as_ptr(), input.len() as isize);
            if cf_data.is_null() {
                return Err(ZippixError::Decode("创建 CFData 失败".into()));
            }
            let _data_guard = ScopedCf(cf_data);

            let src = CGImageSourceCreateWithData(cf_data, ptr::null());
            if src.is_null() {
                return Err(ZippixError::Decode("ImageIO 无法识别 HEIC 数据".into()));
            }
            let _src_guard = ScopedCf(src);

            let cg_img = CGImageSourceCreateImageAtIndex(src, 0, ptr::null());
            if cg_img.is_null() {
                return Err(ZippixError::Decode("ImageIO 解码 HEIC 图像失败".into()));
            }

            let w = CGImageGetWidth(cg_img);
            let h = CGImageGetHeight(cg_img);
            if w == 0 || h == 0 {
                CGImageRelease(cg_img);
                return Err(ZippixError::Decode("HEIC 图像尺寸为空".into()));
            }

            let mut orient: i32 = 1;
            let props = CGImageSourceCopyPropertiesAtIndex(src, 0, ptr::null());
            if !props.is_null() {
                let val = CFDictionaryGetValue(props, kCGImagePropertyOrientation);
                if !val.is_null() {
                    let mut out_val: i32 = 1;
                    if CFNumberGetValue(
                        val,
                        K_CF_NUMBER_SINT32_TYPE,
                        &mut out_val as *mut i32 as *mut c_void,
                    ) {
                        orient = out_val;
                    }
                }
                CFRelease(props);
            }

            let mut space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
            if space.is_null() {
                space = CGColorSpaceCreateDeviceRGB();
            }
            let mut rgba = vec![0u8; w * h * 4];
            let ctx = CGBitmapContextCreate(
                rgba.as_mut_ptr() as *mut c_void,
                w,
                h,
                8,
                w * 4,
                space,
                K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST | K_CG_BITMAP_BYTE_ORDER_32_BIG,
            );
            CGColorSpaceRelease(space);
            if ctx.is_null() {
                CGImageRelease(cg_img);
                return Err(ZippixError::Decode("创建 CoreGraphics 上下文失败".into()));
            }

            let rect = CGRect {
                origin: CGPoint { x: 0.0, y: 0.0 },
                size: CGSize {
                    width: w as f64,
                    height: h as f64,
                },
            };
            CGContextDrawImage(ctx, rect, cg_img);
            CGContextRelease(ctx);
            CGImageRelease(cg_img);

            // Un-premultiply RGBA for straight-alpha pipeline
            for px in rgba.as_chunks_mut::<4>().0 {
                let a = px[3];
                if a > 0 && a < 255 {
                    let af = a as f32 / 255.0;
                    px[0] = (px[0] as f32 / af).round().clamp(0.0, 255.0) as u8;
                    px[1] = (px[1] as f32 / af).round().clamp(0.0, 255.0) as u8;
                    px[2] = (px[2] as f32 / af).round().clamp(0.0, 255.0) as u8;
                }
            }

            let decoded = DecodedImage {
                width: w as u32,
                height: h as u32,
                rgba,
            };
            Ok(crate::exif::apply_orientation(decoded, orient as u16))
        }
    }

    pub fn encode(img: &DecodedImage, quality: u8) -> Result<Vec<u8>, ZippixError> {
        unsafe {
            // Premultiply alpha for CoreGraphics RGBA bitmap
            let mut premul = img.rgba.clone();
            for px in premul.as_chunks_mut::<4>().0 {
                let a = px[3] as u32;
                if a < 255 {
                    px[0] = ((px[0] as u32 * a + 127) / 255) as u8;
                    px[1] = ((px[1] as u32 * a + 127) / 255) as u8;
                    px[2] = ((px[2] as u32 * a + 127) / 255) as u8;
                }
            }

            let provider = CGDataProviderCreateWithData(
                ptr::null_mut(),
                premul.as_ptr() as *const c_void,
                premul.len(),
                None,
            );
            if provider.is_null() {
                return Err(ZippixError::Encode("创建 CGDataProvider 失败".into()));
            }

            let mut space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
            if space.is_null() {
                space = CGColorSpaceCreateDeviceRGB();
            }

            let cg_img = CGImageCreate(
                img.width as usize,
                img.height as usize,
                8,
                32,
                (img.width as usize) * 4,
                space,
                K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST | K_CG_BITMAP_BYTE_ORDER_32_BIG,
                provider,
                ptr::null(),
                true,
                K_CG_RENDERING_INTENT_DEFAULT,
            );
            CGColorSpaceRelease(space);
            CGDataProviderRelease(provider);

            if cg_img.is_null() {
                return Err(ZippixError::Encode("创建 CGImage 失败".into()));
            }

            let out_data = CFDataCreateMutable(ptr::null(), 0);
            if out_data.is_null() {
                CGImageRelease(cg_img);
                return Err(ZippixError::Encode("创建输出缓冲区失败".into()));
            }
            let _out_guard = ScopedCf(out_data);

            let uti_c = c"public.heic";
            let uti = CFStringCreateWithCString(ptr::null(), uti_c.as_ptr(), K_CF_STRING_ENCODING_UTF8);
            if uti.is_null() {
                CGImageRelease(cg_img);
                return Err(ZippixError::Encode("创建 HEIC UTI 失败".into()));
            }
            let _uti_guard = ScopedCf(uti);

            let dest = CGImageDestinationCreateWithData(out_data, uti, 1, ptr::null());
            if dest.is_null() {
                CGImageRelease(cg_img);
                return Err(ZippixError::Encode("系统无法创建 HEIC 编码目标".into()));
            }
            let _dest_guard = ScopedCf(dest);

            let q_f64: f64 = (quality.clamp(5, 100) as f64) / 100.0;
            let q_num = CFNumberCreate(
                ptr::null(),
                K_CF_NUMBER_FLOAT64_TYPE,
                &q_f64 as *const f64 as *const c_void,
            );
            let _q_guard = ScopedCf(q_num);

            let keys = [kCGImageDestinationLossyCompressionQuality];
            let values = [q_num];
            let props = CFDictionaryCreate(
                ptr::null(),
                keys.as_ptr(),
                values.as_ptr(),
                1,
                &kCFTypeDictionaryKeyCallBacks,
                &kCFTypeDictionaryValueCallBacks,
            );
            let _props_guard = ScopedCf(props);

            CGImageDestinationAddImage(dest, cg_img, props);
            let ok = CGImageDestinationFinalize(dest);
            CGImageRelease(cg_img);

            if !ok {
                return Err(ZippixError::Encode("ImageIO HEIC 编码完成失败".into()));
            }

            let len = CFDataGetLength(out_data) as usize;
            let ptr = CFDataGetBytePtr(out_data);
            let bytes = std::slice::from_raw_parts(ptr, len).to_vec();
            Ok(bytes)
        }
    }
}
