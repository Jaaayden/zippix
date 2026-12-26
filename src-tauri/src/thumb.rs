use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

use tauri::http::{header, Request, Response, StatusCode};
use tauri::UriSchemeResponder;
use zippix_core::{detect_format, make_thumbnail_jpeg, ImageFormat};

use crate::io::normalize_path_key;

pub const THUMBNAIL_MAX_DIM: u32 = 96;
const MAX_CACHE_BYTES: usize = 64 * 1024 * 1024; // 64 MiB soft cap
const MAX_THUMBNAIL_SOURCE_BYTES: u64 = 40 * 1024 * 1024; // 40 MiB cap for fallback decoding
const JPEG_EXIF_PREFIX_BYTES: u64 = 128 * 1024;

#[cfg(target_os = "macos")]
const PREWARM_THREADS: usize = 2;
#[cfg(not(target_os = "macos"))]
const PREWARM_THREADS: usize = 1;

#[derive(Debug, Clone)]
pub struct CachedThumbnail {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
}

#[derive(Clone)]
pub struct ThumbStore {
    next_id: Arc<AtomicU64>,
    generation: Arc<AtomicU64>,
    id_to_path: Arc<RwLock<HashMap<u64, PathBuf>>>,
    path_to_id: Arc<RwLock<HashMap<String, u64>>>,
    cache: Arc<RwLock<HashMap<u64, Option<CachedThumbnail>>>>,
    cache_bytes: Arc<AtomicUsize>,
    ondemand_pool: Arc<rayon::ThreadPool>,
    prewarm_pool: Arc<rayon::ThreadPool>,
}

impl Default for ThumbStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ThumbStore {
    pub fn new() -> Self {
        let ondemand_pool = rayon::ThreadPoolBuilder::new()
            .num_threads(4)
            .thread_name(|i| format!("zippix-thumb-od-{i}"))
            .build()
            .expect("failed to build on-demand thumbnail thread pool");
        let prewarm_pool = rayon::ThreadPoolBuilder::new()
            .num_threads(PREWARM_THREADS)
            .thread_name(|i| format!("zippix-thumb-pw-{i}"))
            .build()
            .expect("failed to build pre-warm thumbnail thread pool");
        Self {
            // Monotonically increasing across clears so immutable WebView caches never collide.
            next_id: Arc::new(AtomicU64::new(1)),
            generation: Arc::new(AtomicU64::new(0)),
            id_to_path: Arc::new(RwLock::new(HashMap::new())),
            path_to_id: Arc::new(RwLock::new(HashMap::new())),
            cache: Arc::new(RwLock::new(HashMap::new())),
            cache_bytes: Arc::new(AtomicUsize::new(0)),
            ondemand_pool: Arc::new(ondemand_pool),
            prewarm_pool: Arc::new(prewarm_pool),
        }
    }

    pub fn register_path(&self, path: &Path) -> u64 {
        let key = normalize_path_key(path);
        if let Ok(map) = self.path_to_id.read() {
            if let Some(&id) = map.get(&key) {
                return id;
            }
        }
        let mut p2i = self.path_to_id.write().unwrap_or_else(|e| e.into_inner());
        if let Some(&id) = p2i.get(&key) {
            return id;
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let owned = path.to_path_buf();
        p2i.insert(key, id);
        drop(p2i);

        let mut i2p = self.id_to_path.write().unwrap_or_else(|e| e.into_inner());
        i2p.insert(id, owned);
        id
    }

    pub fn lookup_id(&self, path: &Path) -> Option<u64> {
        let key = normalize_path_key(path);
        self.path_to_id.read().ok().and_then(|m| m.get(&key).copied())
    }

    pub fn has_cached(&self, id: u64) -> bool {
        self.cache.read().ok().is_some_and(|m| m.contains_key(&id))
    }

    pub fn put_cached(&self, id: u64, thumb: Option<CachedThumbnail>) {
        let add_len = thumb.as_ref().map(|t| t.bytes.len()).unwrap_or(0);
        if add_len > 0 && self.cache_bytes.load(Ordering::Relaxed) >= MAX_CACHE_BYTES {
            return;
        }
        let mut cache = self.cache.write().unwrap_or_else(|e| e.into_inner());
        if let std::collections::hash_map::Entry::Vacant(e) = cache.entry(id) {
            if add_len > 0 {
                if self.cache_bytes.load(Ordering::Relaxed) + add_len > MAX_CACHE_BYTES {
                    return;
                }
                self.cache_bytes.fetch_add(add_len, Ordering::Relaxed);
            }
            e.insert(thumb);
        }
    }

    pub fn clear(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.id_to_path
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.path_to_id
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.cache
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.cache_bytes.store(0, Ordering::Relaxed);
    }

    pub fn prewarm_ids(&self, ids: Vec<u64>) {
        if ids.is_empty() {
            return;
        }
        let gen = self.generation.load(Ordering::SeqCst);
        let ids = Arc::new(ids);
        let cursor = Arc::new(AtomicUsize::new(0));
        let worker_count = ids.len().min(PREWARM_THREADS);
        for _ in 0..worker_count {
            let store = self.clone();
            let ids = Arc::clone(&ids);
            let cursor = Arc::clone(&cursor);
            self.prewarm_pool.spawn(move || loop {
                if store.generation.load(Ordering::SeqCst) != gen {
                    break;
                }
                if store.cache_bytes.load(Ordering::Relaxed) >= MAX_CACHE_BYTES {
                    break;
                }
                let idx = cursor.fetch_add(1, Ordering::Relaxed);
                let Some(&id) = ids.get(idx) else {
                    break;
                };
                if store.has_cached(id) {
                    continue;
                }
                let Some(path) = store.id_to_path.read().ok().and_then(|m| m.get(&id).cloned())
                else {
                    continue;
                };
                let thumb = generate_thumbnail_for_path(&path, THUMBNAIL_MAX_DIM);
                if store.generation.load(Ordering::SeqCst) != gen {
                    break;
                }
                store.put_cached(id, thumb);
            });
        }
    }

    pub fn handle_protocol_request(&self, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
        let raw_id = request.uri().path().trim_start_matches('/');
        let Ok(id) = raw_id.parse::<u64>() else {
            responder.respond(build_response(None));
            return;
        };

        // Fast path: cache hit returns synchronously (< 0.05 ms, no thread hop)
        if let Ok(cache) = self.cache.read() {
            if let Some(entry) = cache.get(&id) {
                responder.respond(build_response(entry.clone()));
                return;
            }
        }

        let Some(path) = self.id_to_path.read().ok().and_then(|m| m.get(&id).cloned()) else {
            responder.respond(build_response(None));
            return;
        };

        let store = self.clone();
        self.ondemand_pool.spawn(move || {
            if let Ok(cache) = store.cache.read() {
                if let Some(entry) = cache.get(&id) {
                    responder.respond(build_response(entry.clone()));
                    return;
                }
            }
            let thumb = generate_thumbnail_for_path(&path, THUMBNAIL_MAX_DIM);
            store.put_cached(id, thumb.clone());
            responder.respond(build_response(thumb));
        });
    }
}

fn build_response(thumb: Option<CachedThumbnail>) -> Response<Vec<u8>> {
    match thumb {
        Some(tb) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, tb.mime)
            .header(header::CACHE_CONTROL, "public, max-age=3600, immutable")
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .body(tb.bytes)
            .unwrap_or_else(|_| Response::new(Vec::new())),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .header(header::CACHE_CONTROL, "no-store")
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .body(Vec::new())
            .unwrap_or_else(|_| Response::new(Vec::new())),
    }
}

pub fn generate_thumbnail_for_path(path: &Path, max_dim: u32) -> Option<CachedThumbnail> {
    if !path.is_file() {
        return None;
    }

    let is_svg = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    if is_svg {
        let meta = fs::metadata(path).ok()?;
        if meta.len() > MAX_THUMBNAIL_SOURCE_BYTES {
            return None;
        }
        let raw = fs::read(path).ok()?;
        if raw.len() <= 64 * 1024 {
            return Some(CachedThumbnail {
                bytes: raw,
                mime: "image/svg+xml",
            });
        }
        let name = path.file_name().and_then(|s| s.to_str());
        let bytes = make_thumbnail_jpeg(&raw, name, max_dim).ok()?;
        return Some(CachedThumbnail {
            bytes,
            mime: "image/jpeg",
        });
    }

    #[cfg(target_os = "macos")]
    if let Some(tb) = macos_imageio_thumbnail(path, max_dim) {
        return Some(tb);
    }

    make_thumbnail_fallback(path, max_dim)
}

fn try_jpeg_exif_prefix_thumbnail(path: &Path, max_dim: u32) -> Option<CachedThumbnail> {
    let mut file = fs::File::open(path).ok()?;
    let mut prefix = Vec::with_capacity(JPEG_EXIF_PREFIX_BYTES as usize);
    (&mut file)
        .take(JPEG_EXIF_PREFIX_BYTES)
        .read_to_end(&mut prefix)
        .ok()?;
    if !prefix.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let bytes = zippix_core::make_thumbnail_jpeg_from_exif_prefix(&prefix, max_dim)?;
    Some(CachedThumbnail {
        bytes,
        mime: "image/jpeg",
    })
}

fn make_thumbnail_fallback(path: &Path, max_dim: u32) -> Option<CachedThumbnail> {
    let maybe_jpeg = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"));
    if maybe_jpeg {
        if let Some(tb) = try_jpeg_exif_prefix_thumbnail(path, max_dim) {
            return Some(tb);
        }
    }

    let meta = fs::metadata(path).ok()?;
    if meta.len() > MAX_THUMBNAIL_SOURCE_BYTES {
        return None;
    }
    let raw = fs::read(path).ok()?;
    if !maybe_jpeg && raw.starts_with(&[0xFF, 0xD8]) {
        if let Some(bytes) = zippix_core::make_thumbnail_jpeg_from_exif_prefix(&raw, max_dim) {
            return Some(CachedThumbnail {
                bytes,
                mime: "image/jpeg",
            });
        }
    }
    let name = path.file_name().and_then(|s| s.to_str());
    let fmt = detect_format(&raw, name)?;

    if fmt == ImageFormat::Svg && raw.len() <= 64 * 1024 && detect_format(&raw, None) == Some(ImageFormat::Svg) {
        return Some(CachedThumbnail {
            bytes: raw,
            mime: "image/svg+xml",
        });
    }
    if let Some(magic_fmt) = detect_format(&raw, None) {
        if !matches!(
            magic_fmt,
            ImageFormat::Jpeg | ImageFormat::Heic | ImageFormat::Avif | ImageFormat::Svg
        ) && raw.len() <= 32 * 1024
        {
            return Some(CachedThumbnail {
                bytes: raw,
                mime: magic_fmt.mime_type(),
            });
        }
    }
    let _ = fmt;
    let bytes = make_thumbnail_jpeg(&raw, name, max_dim).ok()?;
    Some(CachedThumbnail {
        bytes,
        mime: "image/jpeg",
    })
}

#[cfg(target_os = "macos")]
fn macos_imageio_thumbnail(path: &Path, max_dim: u32) -> Option<CachedThumbnail> {
    use std::ffi::c_void;
    use std::os::unix::ffi::OsStrExt;
    use std::ptr;

    type CFTypeRef = *const c_void;
    type CFAllocatorRef = *const c_void;
    type CFURLRef = *const c_void;
    type CFStringRef = *const c_void;
    type CFDictionaryRef = *const c_void;
    type CFMutableDictionaryRef = *mut c_void;
    type CFNumberRef = *const c_void;
    type CFDataRef = *const c_void;
    type CFMutableDataRef = *mut c_void;
    type CGImageSourceRef = *const c_void;
    type CGImageDestinationRef = *mut c_void;
    type CGImageRef = *const c_void;

    const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
    const K_CF_NUMBER_SINT32_TYPE: isize = 3;
    const K_CF_NUMBER_FLOAT64_TYPE: isize = 6;

    // CGImageAlphaInfo values without active alpha channel:
    // None (0), NoneSkipLast (5), NoneSkipFirst (6)
    const K_CG_IMAGE_ALPHA_NONE: u32 = 0;
    const K_CG_IMAGE_ALPHA_NONE_SKIP_LAST: u32 = 5;
    const K_CG_IMAGE_ALPHA_NONE_SKIP_FIRST: u32 = 6;

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFTypeDictionaryKeyCallBacks: c_void;
        static kCFTypeDictionaryValueCallBacks: c_void;
        static kCFBooleanTrue: CFTypeRef;
        static kCFBooleanFalse: CFTypeRef;
        fn CFRelease(cf: CFTypeRef);
        fn CFURLCreateFromFileSystemRepresentation(
            allocator: CFAllocatorRef,
            buffer: *const u8,
            buf_len: isize,
            is_directory: u8,
        ) -> CFURLRef;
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
        fn CFNumberCreate(
            allocator: CFAllocatorRef,
            the_type: isize,
            value_ptr: *const c_void,
        ) -> CFNumberRef;
        fn CFDataCreateMutable(allocator: CFAllocatorRef, capacity: isize) -> CFMutableDataRef;
        fn CFDataGetLength(data: CFDataRef) -> isize;
        fn CFDataGetBytePtr(data: CFDataRef) -> *const u8;
        fn CFStringCreateWithCString(
            alloc: CFAllocatorRef,
            c_str: *const i8,
            encoding: u32,
        ) -> CFStringRef;
    }

    #[link(name = "ImageIO", kind = "framework")]
    extern "C" {
        static kCGImageSourceCreateThumbnailFromImageIfAbsent: CFStringRef;
        static kCGImageSourceThumbnailMaxPixelSize: CFStringRef;
        static kCGImageSourceCreateThumbnailWithTransform: CFStringRef;
        static kCGImageSourceShouldCacheImmediately: CFStringRef;
        static kCGImageSourceShouldCache: CFStringRef;
        static kCGImageDestinationLossyCompressionQuality: CFStringRef;
        fn CGImageSourceCreateWithURL(url: CFURLRef, options: CFDictionaryRef) -> CGImageSourceRef;
        fn CGImageSourceCreateThumbnailAtIndex(
            isrc: CGImageSourceRef,
            index: usize,
            options: CFDictionaryRef,
        ) -> CGImageRef;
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
        fn CGImageGetWidth(image: CGImageRef) -> usize;
        fn CGImageGetHeight(image: CGImageRef) -> usize;
        fn CGImageGetAlphaInfo(image: CGImageRef) -> u32;
        fn CGImageRelease(image: CGImageRef);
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

    let path_bytes = path.as_os_str().as_bytes();
    if path_bytes.is_empty() {
        return None;
    }

    unsafe {
        let cf_url = CFURLCreateFromFileSystemRepresentation(
            ptr::null(),
            path_bytes.as_ptr(),
            path_bytes.len() as isize,
            0,
        );
        if cf_url.is_null() {
            return None;
        }
        let _url_guard = ScopedCf(cf_url);

        let src = CGImageSourceCreateWithURL(cf_url, ptr::null());
        if src.is_null() {
            return None;
        }
        let _src_guard = ScopedCf(src);

        let opts = CFDictionaryCreateMutable(
            ptr::null(),
            5,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        );
        if opts.is_null() {
            return None;
        }
        let _opts_guard = ScopedCf(opts);

        let max_px: i32 = max_dim.clamp(32, 256) as i32;
        let max_px_num = CFNumberCreate(
            ptr::null(),
            K_CF_NUMBER_SINT32_TYPE,
            &max_px as *const i32 as *const c_void,
        );
        if max_px_num.is_null() {
            return None;
        }
        let _max_px_guard = ScopedCf(max_px_num);

        CFDictionarySetValue(opts, kCGImageSourceCreateThumbnailFromImageIfAbsent, kCFBooleanTrue);
        CFDictionarySetValue(opts, kCGImageSourceThumbnailMaxPixelSize, max_px_num);
        CFDictionarySetValue(opts, kCGImageSourceCreateThumbnailWithTransform, kCFBooleanTrue);
        CFDictionarySetValue(opts, kCGImageSourceShouldCacheImmediately, kCFBooleanTrue);
        CFDictionarySetValue(opts, kCGImageSourceShouldCache, kCFBooleanFalse);

        let cg_thumb = CGImageSourceCreateThumbnailAtIndex(src, 0, opts);
        if cg_thumb.is_null() {
            return None;
        }
        let _thumb_guard = ScopedCgImage(cg_thumb);

        let w = CGImageGetWidth(cg_thumb);
        let h = CGImageGetHeight(cg_thumb);
        if w == 0 || h == 0 {
            return None;
        }

        let alpha = CGImageGetAlphaInfo(cg_thumb);
        let is_opaque = matches!(
            alpha,
            K_CG_IMAGE_ALPHA_NONE | K_CG_IMAGE_ALPHA_NONE_SKIP_LAST | K_CG_IMAGE_ALPHA_NONE_SKIP_FIRST
        );

        let (uti_c, mime): (&std::ffi::CStr, &'static str) = if is_opaque {
            (c"public.jpeg", "image/jpeg")
        } else {
            (c"public.png", "image/png")
        };

        let out_data = CFDataCreateMutable(ptr::null(), 0);
        if out_data.is_null() {
            return None;
        }
        let _out_guard = ScopedCf(out_data);

        let uti = CFStringCreateWithCString(ptr::null(), uti_c.as_ptr(), K_CF_STRING_ENCODING_UTF8);
        if uti.is_null() {
            return None;
        }
        let _uti_guard = ScopedCf(uti);

        let dest = CGImageDestinationCreateWithData(out_data, uti, 1, ptr::null());
        if dest.is_null() {
            return None;
        }
        let _dest_guard = ScopedCf(dest);

        if is_opaque {
            let props = CFDictionaryCreateMutable(
                ptr::null(),
                1,
                &kCFTypeDictionaryKeyCallBacks,
                &kCFTypeDictionaryValueCallBacks,
            );
            if props.is_null() {
                return None;
            }
            let _props_guard = ScopedCf(props);

            let q_f64: f64 = 0.72;
            let q_num = CFNumberCreate(
                ptr::null(),
                K_CF_NUMBER_FLOAT64_TYPE,
                &q_f64 as *const f64 as *const c_void,
            );
            if q_num.is_null() {
                return None;
            }
            let _q_guard = ScopedCf(q_num);
            CFDictionarySetValue(props, kCGImageDestinationLossyCompressionQuality, q_num);
            CGImageDestinationAddImage(dest, cg_thumb, props);
        } else {
            CGImageDestinationAddImage(dest, cg_thumb, ptr::null());
        }

        if !CGImageDestinationFinalize(dest) {
            return None;
        }

        let len = CFDataGetLength(out_data);
        let data_ptr = CFDataGetBytePtr(out_data);
        if len <= 0 || data_ptr.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(data_ptr, len as usize).to_vec();
        Some(CachedThumbnail { bytes, mime })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use zippix_core::{DecodedImage, EncodeMetadata};

    fn make_oriented_exif(orientation: u16) -> Vec<u8> {
        let mut tiff = Vec::new();
        tiff.extend_from_slice(b"II");
        tiff.extend_from_slice(&42u16.to_le_bytes());
        tiff.extend_from_slice(&8u32.to_le_bytes());
        tiff.extend_from_slice(&1u16.to_le_bytes());
        tiff.extend_from_slice(&0x0112u16.to_le_bytes());
        tiff.extend_from_slice(&3u16.to_le_bytes());
        tiff.extend_from_slice(&1u32.to_le_bytes());
        tiff.extend_from_slice(&orientation.to_le_bytes());
        tiff.extend_from_slice(&0u16.to_le_bytes());
        tiff.extend_from_slice(&0u32.to_le_bytes());
        tiff
    }

    fn make_rgba_image(width: u32, height: u32, with_alpha: bool) -> DecodedImage {
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let r = (x * 255 / width.max(1)) as u8;
                let g = (y * 255 / height.max(1)) as u8;
                let b = (((x + y) * 127) / (width + height).max(1)) as u8;
                let a = if with_alpha && x < width / 3 { 100 } else { 255 };
                rgba.extend_from_slice(&[r, g, b, a]);
            }
        }
        DecodedImage { width, height, rgba }
    }

    #[test]
    fn generates_upright_jpeg_alpha_png_svg_and_skips_invalid() {
        let dir = TempDir::new().unwrap();

        // 1. Oriented JPEG (120x80 with Orientation=6 -> upright height > width)
        let img = make_rgba_image(120, 80, false);
        let jpg_bytes = zippix_core::codecs::jpeg::encode_with_meta(
            &img,
            88,
            &EncodeMetadata {
                exif: Some(make_oriented_exif(6)),
                icc_profile: None,
            },
        )
        .unwrap();
        let jpg_path = dir.path().join("rot.jpg");
        fs::write(&jpg_path, jpg_bytes).unwrap();
        let jpg_tb = generate_thumbnail_for_path(&jpg_path, 96).expect("jpeg thumb");
        assert_eq!(jpg_tb.mime, "image/jpeg");
        let (jpg_dec, _) = zippix_core::decode_to_rgba(&jpg_tb.bytes, Some("t.jpg")).unwrap();
        assert!(jpg_dec.width <= 96 && jpg_dec.height <= 96);
        assert!(
            jpg_dec.height > jpg_dec.width,
            "expected upright thumb, got {}x{}",
            jpg_dec.width,
            jpg_dec.height
        );

        // 2. Transparent PNG: ImageIO (macOS) resizes to <= 96px; fallback intentionally
        //    passes through valid <= 32 KiB non-JPEG raster files to skip decode/encode overhead.
        let alpha_img = make_rgba_image(160, 120, true);
        let png_bytes = zippix_core::codecs::png::encode_rgba_fast_png(&alpha_img).unwrap();
        let png_path = dir.path().join("alpha.png");
        fs::write(&png_path, png_bytes).unwrap();
        let png_tb = generate_thumbnail_for_path(&png_path, 96).expect("png thumb");
        assert!(matches!(png_tb.mime, "image/png" | "image/jpeg"));
        let (png_dec, _) = zippix_core::decode_to_rgba(&png_tb.bytes, None).unwrap();
        #[cfg(target_os = "macos")]
        assert!(png_dec.width <= 96 && png_dec.height <= 96);
        #[cfg(not(target_os = "macos"))]
        assert!(png_dec.width <= 160 && png_dec.height <= 120);

        // 3. Small SVG stays SVG
        let svg_path = dir.path().join("icon.svg");
        fs::write(
            &svg_path,
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><circle cx="16" cy="16" r="10"/></svg>"#,
        )
        .unwrap();
        let svg_tb = generate_thumbnail_for_path(&svg_path, 96).expect("svg thumb");
        assert_eq!(svg_tb.mime, "image/svg+xml");

        // 4. Corrupt and missing files return None
        let bad_path = dir.path().join("bad.jpg");
        fs::write(&bad_path, b"not an image").unwrap();
        assert!(generate_thumbnail_for_path(&bad_path, 96).is_none());
        assert!(generate_thumbnail_for_path(&dir.path().join("missing.jpg"), 96).is_none());
    }

    #[test]
    fn thumb_store_registers_dedups_prewarms_and_clears() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("sample.jpg");
        let img = make_rgba_image(100, 60, false);
        let bytes = zippix_core::codecs::jpeg::encode(&img, 85).unwrap();
        fs::write(&path, bytes).unwrap();

        let store = ThumbStore::new();
        let id1 = store.register_path(&path);
        let id2 = store.register_path(&path);
        assert_eq!(id1, id2);
        assert_eq!(store.lookup_id(&path), Some(id1));
        assert!(!store.has_cached(id1));

        store.prewarm_ids(vec![id1]);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !store.has_cached(id1) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(store.has_cached(id1));

        store.clear();
        assert_eq!(store.lookup_id(&path), None);
        assert!(!store.has_cached(id1));
        let id3 = store.register_path(&path);
        assert!(id3 > id1, "IDs must keep increasing across clears");
    }

    #[test]
    fn fallback_handles_scaled_jpeg_and_embedded_exif_thumbnail() {
        let dir = TempDir::new().unwrap();

        // 1. Large oriented JPEG without EXIF thumbnail (tests zune-jpeg scaled IDCT + orientation)
        let large_img = make_rgba_image(1200, 800, false);
        let large_jpg = zippix_core::codecs::jpeg::encode_with_meta(
            &large_img,
            85,
            &EncodeMetadata {
                exif: Some(make_oriented_exif(6)),
                icc_profile: None,
            },
        )
        .unwrap();
        let large_path = dir.path().join("large.jpg");
        fs::write(&large_path, large_jpg).unwrap();
        let scaled_tb = make_thumbnail_fallback(&large_path, 96).expect("scaled jpeg thumb");
        assert_eq!(scaled_tb.mime, "image/jpeg");
        let (dec, _) = zippix_core::decode_to_rgba(&scaled_tb.bytes, Some("t.jpg")).unwrap();
        assert!(dec.width <= 96 && dec.height <= 96);
        assert!(dec.height > dec.width, "expected upright thumb, got {}x{}", dec.width, dec.height);

        // 2. JPEG with embedded IFD1 red thumbnail inside a blue main image
        let main_img = {
            let mut rgba = Vec::with_capacity(640 * 480 * 4);
            for _ in 0..(640 * 480) {
                rgba.extend_from_slice(&[10, 40, 230, 255]);
            }
            DecodedImage { width: 640, height: 480, rgba }
        };
        let thumb_img = {
            let mut rgba = Vec::with_capacity(64 * 48 * 4);
            for _ in 0..(64 * 48) {
                rgba.extend_from_slice(&[230, 20, 20, 255]);
            }
            DecodedImage { width: 64, height: 48, rgba }
        };
        let embedded = zippix_core::codecs::jpeg::encode(&thumb_img, 80).unwrap();
        let mut tiff = Vec::new();
        tiff.extend_from_slice(b"II");
        tiff.extend_from_slice(&42u16.to_le_bytes());
        tiff.extend_from_slice(&8u32.to_le_bytes());
        // IFD0: 1 entry (Orientation=6) + next IFD offset
        tiff.extend_from_slice(&1u16.to_le_bytes());
        tiff.extend_from_slice(&0x0112u16.to_le_bytes());
        tiff.extend_from_slice(&3u16.to_le_bytes());
        tiff.extend_from_slice(&1u32.to_le_bytes());
        tiff.extend_from_slice(&6u16.to_le_bytes());
        tiff.extend_from_slice(&0u16.to_le_bytes());
        let ifd1_off = (8 + 2 + 12 + 4) as u32;
        tiff.extend_from_slice(&ifd1_off.to_le_bytes());
        // IFD1: 2 entries (JPEGInterchangeFormat=0x0201, Length=0x0202)
        tiff.extend_from_slice(&2u16.to_le_bytes());
        let thumb_data_off = ifd1_off + 2 + 2 * 12 + 4;
        tiff.extend_from_slice(&0x0201u16.to_le_bytes());
        tiff.extend_from_slice(&4u16.to_le_bytes());
        tiff.extend_from_slice(&1u32.to_le_bytes());
        tiff.extend_from_slice(&thumb_data_off.to_le_bytes());
        tiff.extend_from_slice(&0x0202u16.to_le_bytes());
        tiff.extend_from_slice(&4u16.to_le_bytes());
        tiff.extend_from_slice(&1u32.to_le_bytes());
        tiff.extend_from_slice(&(embedded.len() as u32).to_le_bytes());
        tiff.extend_from_slice(&0u32.to_le_bytes());
        tiff.extend_from_slice(&embedded);

        let exif_jpg = zippix_core::codecs::jpeg::encode_with_meta(
            &main_img,
            85,
            &EncodeMetadata {
                exif: Some(tiff),
                icc_profile: None,
            },
        )
        .unwrap();
        let exif_path = dir.path().join("with_exif_thumb.jpg");
        fs::write(&exif_path, exif_jpg).unwrap();
        let exif_tb = make_thumbnail_fallback(&exif_path, 96).expect("exif thumb");
        let (exif_dec, _) = zippix_core::decode_to_rgba(&exif_tb.bytes, Some("t.jpg")).unwrap();
        assert!(exif_dec.height > exif_dec.width, "expected upright embedded thumb");
        let cx = (exif_dec.width / 2) as usize;
        let cy = (exif_dec.height / 2) as usize;
        let idx = (cy * exif_dec.width as usize + cx) * 4;
        assert!(
            exif_dec.rgba[idx] > 180 && exif_dec.rgba[idx + 2] < 80,
            "expected red embedded thumbnail, got {:?}",
            &exif_dec.rgba[idx..idx + 4]
        );
    }
}
