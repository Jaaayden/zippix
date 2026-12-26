#[cfg(not(all(target_os = "macos", feature = "native-heic-macos")))]
use crate::metadata::EncodeMetadata;
#[cfg(not(all(target_os = "macos", feature = "native-heic-macos")))]
use crate::{DecodedImage, ZippixError};

pub fn capabilities() -> (bool, bool) {
    #[cfg(all(target_os = "macos", feature = "native-heic-macos"))]
    {
        (true, true)
    }
    #[cfg(all(not(target_os = "macos"), feature = "heic-libheif"))]
    {
        macos_unused_libheif_caps()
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
    // Non-macOS currently supports HEIC decoding only.
    (has_dec, false)
}

#[cfg(all(target_os = "macos", feature = "native-heic-macos"))]
pub use macos_imageio::{decode, decode_with_icc, encode, encode_with_meta};

#[cfg(all(not(target_os = "macos"), feature = "heic-libheif"))]
pub fn decode(input: &[u8]) -> Result<DecodedImage, ZippixError> {
    Ok(decode_with_icc(input)?.0)
}

#[cfg(all(not(target_os = "macos"), feature = "heic-libheif"))]
pub fn decode_with_icc(input: &[u8]) -> Result<(DecodedImage, Option<Vec<u8>>), ZippixError> {
    use libheif_rs::{ColorSpace, HeifContext, LibHeif, RgbChroma};
    let lib = LibHeif::new();
    let ctx = HeifContext::read_from_bytes(input)
        .map_err(|e| ZippixError::Decode(format!("HEIC parse failed: {e}")))?;
    let handle = ctx
        .primary_image_handle()
        .map_err(|e| ZippixError::Decode(format!("HEIC failed to read primary image: {e}")))?;
    let image = lib
        .decode(&handle, ColorSpace::Rgb(RgbChroma::Rgba), None)
        .map_err(|e| ZippixError::Decode(format!("HEIC decode failed: {e}")))?;
    let plane = image
        .planes()
        .interleaved
        .ok_or_else(|| ZippixError::Decode("HEIC missing interleaved RGBA plane".into()))?;
    let width = plane.width;
    let height = plane.height;
    let stride = plane.stride;
    let mut rgba = Vec::with_capacity((width as usize) * (height as usize) * 4);
    for y in 0..height as usize {
        let row_start = y * stride;
        let row_end = row_start + (width as usize) * 4;
        rgba.extend_from_slice(&plane.data[row_start..row_end]);
    }
    let icc = crate::metadata::extract_isobmff_icc(input);
    Ok((
        DecodedImage {
            width,
            height,
            rgba,
        },
        icc,
    ))
}

#[cfg(all(not(target_os = "macos"), feature = "heic-libheif"))]
pub fn encode(_img: &DecodedImage, _quality: u8) -> Result<Vec<u8>, ZippixError> {
    Err(ZippixError::PlatformUnsupported(
        "HEIC encoding is not bundled on this platform; choose WebP / JPG / PNG / AVIF".into(),
    ))
}

#[cfg(all(not(target_os = "macos"), feature = "heic-libheif"))]
pub fn encode_with_meta(
    img: &DecodedImage,
    quality: u8,
    _meta: &EncodeMetadata,
) -> Result<Vec<u8>, ZippixError> {
    encode(img, quality)
}

#[cfg(not(any(
    all(target_os = "macos", feature = "native-heic-macos"),
    all(not(target_os = "macos"), feature = "heic-libheif")
)))]
pub fn decode(_input: &[u8]) -> Result<DecodedImage, ZippixError> {
    Err(ZippixError::PlatformUnsupported("HEIC decoding".into()))
}

#[cfg(not(any(
    all(target_os = "macos", feature = "native-heic-macos"),
    all(not(target_os = "macos"), feature = "heic-libheif")
)))]
pub fn decode_with_icc(_input: &[u8]) -> Result<(DecodedImage, Option<Vec<u8>>), ZippixError> {
    Err(ZippixError::PlatformUnsupported("HEIC decoding".into()))
}

#[cfg(not(any(
    all(target_os = "macos", feature = "native-heic-macos"),
    all(not(target_os = "macos"), feature = "heic-libheif")
)))]
pub fn encode(_img: &DecodedImage, _quality: u8) -> Result<Vec<u8>, ZippixError> {
    Err(ZippixError::PlatformUnsupported("HEIC encoding".into()))
}

#[cfg(not(any(
    all(target_os = "macos", feature = "native-heic-macos"),
    all(not(target_os = "macos"), feature = "heic-libheif")
)))]
pub fn encode_with_meta(
    img: &DecodedImage,
    quality: u8,
    _meta: &EncodeMetadata,
) -> Result<Vec<u8>, ZippixError> {
    encode(img, quality)
}

#[cfg(all(target_os = "macos", feature = "native-heic-macos"))]
mod macos_imageio {
    use std::ffi::c_void;
    use std::ptr;

    use crate::metadata::EncodeMetadata;
    use crate::{DecodedImage, ZippixError};

    type CFTypeRef = *const c_void;
    type CFDataRef = *const c_void;
    type CFMutableDataRef = *mut c_void;
    type CFStringRef = *const c_void;
    type CFDictionaryRef = *const c_void;
    type CFMutableDictionaryRef = *mut c_void;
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
    const K_CG_COLOR_SPACE_MODEL_RGB: i32 = 1;
    const MAX_EXIF_BRIDGE_BYTES: usize = 65_527;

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
        fn CFDictionaryCreateMutable(
            allocator: CFAllocatorRef,
            capacity: isize,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> CFMutableDictionaryRef;
        fn CFDictionarySetValue(
            dict: CFMutableDictionaryRef,
            key: *const c_void,
            value: *const c_void,
        );
        fn CFDictionaryGetValue(dict: CFDictionaryRef, key: *const c_void) -> *const c_void;
    }

    #[link(name = "ImageIO", kind = "framework")]
    extern "C" {
        static kCGImageDestinationLossyCompressionQuality: CFStringRef;
        static kCGImagePropertyOrientation: CFStringRef;
        static kCGImagePropertyExifDictionary: CFStringRef;
        static kCGImagePropertyTIFFDictionary: CFStringRef;
        static kCGImagePropertyGPSDictionary: CFStringRef;
        fn CGImageSourceCreateWithData(data: CFDataRef, options: CFDictionaryRef)
            -> CGImageSourceRef;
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
        fn CGColorSpaceGetModel(space: CGColorSpaceRef) -> i32;
        fn CGColorSpaceCopyICCData(space: CGColorSpaceRef) -> CFDataRef;
        fn CGColorSpaceCreateWithICCData(data: CFDataRef) -> CGColorSpaceRef;
        fn CGColorSpaceRelease(space: CGColorSpaceRef);
        fn CGImageGetWidth(image: CGImageRef) -> usize;
        fn CGImageGetHeight(image: CGImageRef) -> usize;
        fn CGImageGetColorSpace(image: CGImageRef) -> CGColorSpaceRef;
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

    struct ScopedCgImage(CGImageRef);
    impl Drop for ScopedCgImage {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CGImageRelease(self.0) };
            }
        }
    }

    pub fn decode(input: &[u8]) -> Result<DecodedImage, ZippixError> {
        Ok(decode_with_icc(input)?.0)
    }

    pub fn decode_with_icc(input: &[u8]) -> Result<(DecodedImage, Option<Vec<u8>>), ZippixError> {
        unsafe {
            let cf_data = CFDataCreate(ptr::null(), input.as_ptr(), input.len() as isize);
            if cf_data.is_null() {
                return Err(ZippixError::Decode("Failed to create CFData".into()));
            }
            let _data_guard = ScopedCf(cf_data);

            let src = CGImageSourceCreateWithData(cf_data, ptr::null());
            if src.is_null() {
                return Err(ZippixError::Decode(
                    "ImageIO failed to recognize HEIC data".into(),
                ));
            }
            let _src_guard = ScopedCf(src);

            let cg_img = CGImageSourceCreateImageAtIndex(src, 0, ptr::null());
            if cg_img.is_null() {
                return Err(ZippixError::Decode(
                    "ImageIO failed to decode HEIC image".into(),
                ));
            }

            let w = CGImageGetWidth(cg_img);
            let h = CGImageGetHeight(cg_img);
            if w == 0 || h == 0 {
                CGImageRelease(cg_img);
                return Err(ZippixError::Decode("HEIC image has zero dimensions".into()));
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

            let mut rgba = vec![0u8; w * h * 4];
            let mut ctx: CGContextRef = ptr::null_mut();
            let mut icc_profile: Option<Vec<u8>> = None;

            // Keep original RGB color space (e.g., Display P3) when supported by CGBitmapContext
            // so returned ICC profile matches decoded pixel values.
            let src_space = CGImageGetColorSpace(cg_img); // Get Rule: do not release
            if !src_space.is_null() && CGColorSpaceGetModel(src_space) == K_CG_COLOR_SPACE_MODEL_RGB
            {
                let icc_cf = CGColorSpaceCopyICCData(src_space); // Copy Rule
                if !icc_cf.is_null() {
                    let _icc_guard = ScopedCf(icc_cf);
                    let candidate_ctx = CGBitmapContextCreate(
                        rgba.as_mut_ptr() as *mut c_void,
                        w,
                        h,
                        8,
                        w * 4,
                        src_space,
                        K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST | K_CG_BITMAP_BYTE_ORDER_32_BIG,
                    );
                    if !candidate_ctx.is_null() {
                        let len = CFDataGetLength(icc_cf) as usize;
                        let ptr = CFDataGetBytePtr(icc_cf);
                        if len > 0 && !ptr.is_null() {
                            icc_profile = Some(std::slice::from_raw_parts(ptr, len).to_vec());
                        }
                        ctx = candidate_ctx;
                    }
                }
            }

            if ctx.is_null() {
                let mut space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
                if space.is_null() {
                    space = CGColorSpaceCreateDeviceRGB();
                }
                ctx = CGBitmapContextCreate(
                    rgba.as_mut_ptr() as *mut c_void,
                    w,
                    h,
                    8,
                    w * 4,
                    space,
                    K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST | K_CG_BITMAP_BYTE_ORDER_32_BIG,
                );
                CGColorSpaceRelease(space);
                icc_profile = None;
            }

            if ctx.is_null() {
                CGImageRelease(cg_img);
                return Err(ZippixError::Decode(
                    "Failed to create CoreGraphics bitmap context".into(),
                ));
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
            Ok((
                crate::exif::apply_orientation(decoded, orient as u16),
                icc_profile,
            ))
        }
    }

    pub fn encode(img: &DecodedImage, quality: u8) -> Result<Vec<u8>, ZippixError> {
        encode_with_meta(img, quality, &EncodeMetadata::default())
    }

    pub fn encode_with_meta(
        img: &DecodedImage,
        quality: u8,
        meta: &EncodeMetadata,
    ) -> Result<Vec<u8>, ZippixError> {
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
                return Err(ZippixError::Encode(
                    "Failed to create CGDataProvider".into(),
                ));
            }

            let mut space: CGColorSpaceRef = ptr::null();
            if let Some(icc) = meta.icc_profile.as_deref().filter(|b| !b.is_empty()) {
                let cf_icc = CFDataCreate(ptr::null(), icc.as_ptr(), icc.len() as isize);
                if !cf_icc.is_null() {
                    let custom = CGColorSpaceCreateWithICCData(cf_icc);
                    CFRelease(cf_icc);
                    if !custom.is_null() {
                        space = custom;
                    }
                }
            }
            if space.is_null() {
                space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
            }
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
                return Err(ZippixError::Encode("Failed to create CGImage".into()));
            }
            // Guard ensures cg_img is released BEFORE `premul` is dropped on any path.
            let _img_guard = ScopedCgImage(cg_img);

            let out_data = CFDataCreateMutable(ptr::null(), 0);
            if out_data.is_null() {
                return Err(ZippixError::Encode(
                    "Failed to create output buffer".into(),
                ));
            }
            let _out_guard = ScopedCf(out_data);

            let uti_c = c"public.heic";
            let uti =
                CFStringCreateWithCString(ptr::null(), uti_c.as_ptr(), K_CF_STRING_ENCODING_UTF8);
            if uti.is_null() {
                return Err(ZippixError::Encode("Failed to create HEIC UTI".into()));
            }
            let _uti_guard = ScopedCf(uti);

            let dest = CGImageDestinationCreateWithData(out_data, uti, 1, ptr::null());
            if dest.is_null() {
                return Err(ZippixError::Encode(
                    "System cannot create HEIC encoding destination".into(),
                ));
            }
            let _dest_guard = ScopedCf(dest);

            let props = CFDictionaryCreateMutable(
                ptr::null(),
                0,
                &kCFTypeDictionaryKeyCallBacks,
                &kCFTypeDictionaryValueCallBacks,
            );
            let _props_guard = ScopedCf(props);

            let q_f64: f64 = (quality.clamp(5, 100) as f64) / 100.0;
            let q_num = CFNumberCreate(
                ptr::null(),
                K_CF_NUMBER_FLOAT64_TYPE,
                &q_f64 as *const f64 as *const c_void,
            );
            let _q_guard = ScopedCf(q_num);
            CFDictionarySetValue(props, kCGImageDestinationLossyCompressionQuality, q_num);

            // Re-inject EXIF / TIFF / GPS dictionaries via an in-memory 1x1 JPEG parsed by ImageIO.
            if let Some(exif) = meta
                .exif
                .as_ref()
                .filter(|b| !b.is_empty() && b.len() <= MAX_EXIF_BRIDGE_BYTES)
            {
                let dummy = DecodedImage {
                    width: 1,
                    height: 1,
                    rgba: vec![0, 0, 0, 255],
                };
                let bridge_meta = EncodeMetadata {
                    exif: Some(exif.clone()),
                    icc_profile: None,
                };
                if let Ok(bridge_jpg) = crate::codecs::jpeg::encode_with_meta(&dummy, 75, &bridge_meta)
                {
                    let cf_jpg = CFDataCreate(
                        ptr::null(),
                        bridge_jpg.as_ptr(),
                        bridge_jpg.len() as isize,
                    );
                    if !cf_jpg.is_null() {
                        let _cf_jpg_guard = ScopedCf(cf_jpg);
                        let src = CGImageSourceCreateWithData(cf_jpg, ptr::null());
                        if !src.is_null() {
                            let _src_guard = ScopedCf(src);
                            let src_props = CGImageSourceCopyPropertiesAtIndex(src, 0, ptr::null());
                            if !src_props.is_null() {
                                let _src_props_guard = ScopedCf(src_props);
                                for key in [
                                    kCGImagePropertyExifDictionary,
                                    kCGImagePropertyTIFFDictionary,
                                    kCGImagePropertyGPSDictionary,
                                ] {
                                    let val = CFDictionaryGetValue(src_props, key);
                                    if !val.is_null() {
                                        CFDictionarySetValue(props, key, val);
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Force top-level orientation to normal (1) since pixels are already upright.
            let normal_orient: i32 = 1;
            let orient_num = CFNumberCreate(
                ptr::null(),
                K_CF_NUMBER_SINT32_TYPE,
                &normal_orient as *const i32 as *const c_void,
            );
            let _orient_guard = ScopedCf(orient_num);
            CFDictionarySetValue(props, kCGImagePropertyOrientation, orient_num);

            CGImageDestinationAddImage(dest, cg_img, props);
            let ok = CGImageDestinationFinalize(dest);
            drop(_img_guard);
            drop(premul);

            if !ok {
                return Err(ZippixError::Encode(
                    "ImageIO HEIC encode finalization failed".into(),
                ));
            }

            let len = CFDataGetLength(out_data) as usize;
            let ptr = CFDataGetBytePtr(out_data);
            let bytes = std::slice::from_raw_parts(ptr, len).to_vec();
            Ok(bytes)
        }
    }
}
