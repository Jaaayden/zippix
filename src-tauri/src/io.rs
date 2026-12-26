use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tempfile::NamedTempFile;
use zippix_core::{detect_animation, is_gif_animated_reader, AnimationKind, ImageFormat};

/// Normalize a path into a canonical lookup key suitable for case-insensitive
/// filesystems (Windows NTFS, default macOS APFS) and exact Linux paths.
pub fn normalize_path_key(path: &Path) -> String {
    #[cfg(target_os = "windows")]
    {
        let raw = path.to_string_lossy().replace('/', "\\");
        let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
        stripped.to_lowercase()
    }
    #[cfg(target_os = "macos")]
    {
        path.to_string_lossy().to_lowercase()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        path.to_string_lossy().to_string()
    }
}

/// Returns `true` if `a` and `b` refer to the same physical file or same path
/// (case-insensitive on Windows/macOS). Never delete `orig` if this returns `true`.
pub fn is_same_file_or_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    if cfg!(any(target_os = "windows", target_os = "macos"))
        && normalize_path_key(a) == normalize_path_key(b)
    {
        return true;
    }
    same_file::is_same_file(a, b).unwrap_or(false)
}

pub fn write_atomic(target: &Path, data: &[u8], durable: bool) -> std::io::Result<()> {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let mut tmp = NamedTempFile::new_in(parent)?;
    tmp.write_all(data)?;
    if durable {
        tmp.as_file().sync_all()?;
    }
    tmp.persist(target).map_err(|e| e.error)?;
    Ok(())
}

pub fn resolve_output_path(
    original_path: &Path,
    relative_path: Option<&str>,
    out_fmt: ImageFormat,
    mode: &str,
    custom_dir: Option<&Path>,
    suffix: &str,
) -> PathBuf {
    let stem = original_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    let orig_ext = original_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let new_ext = out_fmt.extension();

    let same_format_ext = orig_ext == new_ext
        || (orig_ext == "jpeg" && new_ext == "jpg")
        || (orig_ext == "heif" && new_ext == "heic");

    if mode == "overwrite" {
        if same_format_ext {
            // Preserve original extension casing (e.g. .JPG, .JPEG, .PNG, .GIF, .HEIF)
            return original_path.to_path_buf();
        }
        return original_path.with_extension(new_ext);
    }

    if mode == "customDir" {
        if let Some(dir) = custom_dir {
            let effective_suffix = suffix;
            if let Some(rel) = relative_path {
                let rel_path = Path::new(rel);
                let rel_parent = rel_path.parent().unwrap_or_else(|| Path::new(""));
                return dir
                    .join(rel_parent)
                    .join(format!("{stem}{effective_suffix}.{new_ext}"));
            }
            return dir.join(format!("{stem}{effective_suffix}.{new_ext}"));
        }
    }

    // Default: originalDir
    let effective_suffix = if same_format_ext && suffix.is_empty() {
        "-zippix"
    } else {
        suffix
    };
    let parent = original_path.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!("{stem}{effective_suffix}.{new_ext}"))
}

fn make_unique_path_avoiding(
    path: PathBuf,
    reserved: &HashSet<String>,
    batch_source_keys: &HashSet<String>,
    own_prev_output: Option<&str>,
) -> PathBuf {
    let parent = path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image")
        .to_string();
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    for idx in 1..100_000 {
        let candidate = if ext.is_empty() {
            parent.join(format!("{stem} ({idx})"))
        } else {
            parent.join(format!("{stem} ({idx}).{ext}"))
        };
        let key = normalize_path_key(&candidate);
        let is_own_prev = own_prev_output == Some(key.as_str());
        if !reserved.contains(&key)
            && !batch_source_keys.contains(&key)
            && (!candidate.exists() || is_own_prev)
        {
            return candidate;
        }
    }
    path
}

/// Thread-safe output path allocator shared across all Rayon workers in a batch.
/// Guarantees zero overwrites between concurrent outputs, batch sources, and
/// unrelated pre-existing files on disk.
pub struct OutputPathAllocator {
    reserved: Mutex<HashSet<String>>,
    batch_source_keys: HashSet<String>,
    known_task_outputs: HashMap<String, String>,
}

impl OutputPathAllocator {
    pub fn new(
        batch_source_keys: HashSet<String>,
        known_task_outputs: HashMap<String, String>,
    ) -> Self {
        Self {
            reserved: Mutex::new(HashSet::new()),
            batch_source_keys,
            known_task_outputs,
        }
    }

    /// Returns `(final_output_path, was_renamed_for_collision)`.
    pub fn allocate(
        &self,
        orig_path: &Path,
        candidate: PathBuf,
        is_overwrite: bool,
    ) -> (PathBuf, bool) {
        let mut reserved = self.reserved.lock().unwrap_or_else(|e| e.into_inner());
        let orig_key = normalize_path_key(orig_path);
        let cand_key = normalize_path_key(&candidate);
        let own_prev = self.known_task_outputs.get(&orig_key).map(String::as_str);

        if is_overwrite && cand_key == orig_key {
            if !reserved.contains(&cand_key) {
                reserved.insert(cand_key);
                return (candidate, false);
            }
            let unique =
                make_unique_path_avoiding(candidate, &reserved, &self.batch_source_keys, own_prev);
            reserved.insert(normalize_path_key(&unique));
            return (unique, true);
        }

        let is_own_previous_output = own_prev == Some(cand_key.as_str());

        let collides = if is_overwrite {
            // Cross-format overwrite
            reserved.contains(&cand_key)
                || self.batch_source_keys.contains(&cand_key)
                || (candidate.exists()
                    && !same_file::is_same_file(&candidate, orig_path).unwrap_or(false)
                    && !is_own_previous_output)
        } else {
            // Non-overwrite (originalDir or customDir)
            cand_key == orig_key
                || reserved.contains(&cand_key)
                || self.batch_source_keys.contains(&cand_key)
                || (candidate.exists() && !is_own_previous_output)
        };

        if collides {
            let unique =
                make_unique_path_avoiding(candidate, &reserved, &self.batch_source_keys, own_prev);
            reserved.insert(normalize_path_key(&unique));
            (unique, true)
        } else {
            reserved.insert(cand_key);
            (candidate, false)
        }
    }
}

/// Safely remove an old original file after a cross-format overwrite succeeded.
/// Prefers moving to the OS Trash / Recycle Bin, falling back to `remove_file`
/// only when Trash is unavailable (e.g. network shares).
/// NEVER deletes if `orig_path` and `written_out_path` refer to the same file.
pub fn remove_old_original_desktop(orig_path: &Path, written_out_path: &Path) {
    if is_same_file_or_path(written_out_path, orig_path)
        || !written_out_path.exists()
        || !orig_path.exists()
    {
        return;
    }
    if trash::delete(orig_path).is_err() {
        let _ = fs::remove_file(orig_path);
    }
}

/// Lightweight animation probe used during directory scanning without reading
/// entire large files into RAM.
pub fn detect_animation_from_file(path: &Path, format: ImageFormat) -> Option<AnimationKind> {
    match format {
        ImageFormat::Gif => {
            let file = File::open(path).ok()?;
            let mut reader = BufReader::with_capacity(16 * 1024, file);
            if is_gif_animated_reader(&mut reader) {
                Some(AnimationKind::Gif)
            } else {
                None
            }
        }
        ImageFormat::Png => detect_apng_from_file(path),
        ImageFormat::Webp | ImageFormat::Avif | ImageFormat::Heic => {
            let file = File::open(path).ok()?;
            let mut buf = Vec::with_capacity(64 * 1024);
            (&file).take(64 * 1024).read_to_end(&mut buf).ok()?;
            detect_animation(&buf, format)
        }
        ImageFormat::Jpeg | ImageFormat::Svg => None,
    }
}

fn detect_apng_from_file(path: &Path) -> Option<AnimationKind> {
    let mut file = File::open(path).ok()?;
    let mut sig = [0u8; 8];
    file.read_exact(&mut sig).ok()?;
    if sig != [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        return None;
    }
    let mut hdr = [0u8; 8];
    for _ in 0..4096 {
        if file.read_exact(&mut hdr).is_err() {
            return None;
        }
        let len = u32::from_be_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]) as u64;
        let chunk_type = &hdr[4..8];
        if chunk_type == b"acTL" && len == 8 {
            let mut frames_buf = [0u8; 4];
            file.read_exact(&mut frames_buf).ok()?;
            let num_frames = u32::from_be_bytes(frames_buf);
            return (num_frames > 1).then_some(AnimationKind::Apng);
        }
        if chunk_type == b"IDAT" || chunk_type == b"IEND" {
            return None;
        }
        // Skip chunk payload + 4-byte CRC
        let skip = len.checked_add(4)?;
        if std::io::Seek::seek(&mut file, std::io::SeekFrom::Current(skip as i64)).is_err() {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn overwrite_preserves_uppercase_extension_casing() {
        let cases = [
            ("/photos/IMG_001.JPG", ImageFormat::Jpeg, "/photos/IMG_001.JPG"),
            ("/photos/IMG_002.JPEG", ImageFormat::Jpeg, "/photos/IMG_002.JPEG"),
            ("/photos/SHOT.PNG", ImageFormat::Png, "/photos/SHOT.PNG"),
            ("/photos/CLIP.GIF", ImageFormat::Gif, "/photos/CLIP.GIF"),
            ("/photos/LIVE.HEIF", ImageFormat::Heic, "/photos/LIVE.HEIF"),
            ("/photos/CLIP.GIF", ImageFormat::Jpeg, "/photos/CLIP.jpg"),
        ];
        for (input, fmt, expected) in cases {
            let out = resolve_output_path(Path::new(input), None, fmt, "overwrite", None, "");
            assert_eq!(out, PathBuf::from(expected), "input={input} fmt={fmt:?}");
        }
    }

    #[test]
    fn allocator_prevents_cross_format_and_external_collisions() {
        let dir = TempDir::new().unwrap();
        let a_gif = dir.path().join("a.gif");
        let a_jpg = dir.path().join("a.jpg");
        let ext_jpg = dir.path().join("ext.jpg");
        let ext_png = dir.path().join("ext.png");
        fs::write(&a_gif, b"gif").unwrap();
        fs::write(&a_jpg, b"jpg").unwrap();
        fs::write(&ext_jpg, b"external").unwrap();
        fs::write(&ext_png, b"png").unwrap();

        let sources: HashSet<String> = [
            normalize_path_key(&a_gif),
            normalize_path_key(&a_jpg),
            normalize_path_key(&ext_png),
        ]
        .into_iter()
        .collect();
        let alloc = OutputPathAllocator::new(sources, HashMap::new());

        // a.jpg keeps its own path in overwrite mode
        let (out_a_jpg, renamed1) = alloc.allocate(&a_jpg, a_jpg.clone(), true);
        assert_eq!(out_a_jpg, a_jpg);
        assert!(!renamed1);

        // a.gif converting to a.jpg MUST NOT collide with batch source a.jpg
        let (out_a_gif, renamed2) = alloc.allocate(&a_gif, dir.path().join("a.jpg"), true);
        assert_eq!(out_a_gif, dir.path().join("a (1).jpg"));
        assert!(renamed2);

        // ext.png converting to ext.jpg MUST NOT clobber unrelated external ext.jpg
        let (out_ext_png, renamed3) = alloc.allocate(&ext_png, ext_jpg.clone(), true);
        assert_eq!(out_ext_png, dir.path().join("ext (1).jpg"));
        assert!(renamed3);
    }

    #[test]
    fn allocator_prevents_non_overwrite_concurrent_collisions() {
        let dir = TempDir::new().unwrap();
        let a_png = dir.path().join("a.png");
        let a_jpg = dir.path().join("a.jpg");
        fs::write(&a_png, b"png").unwrap();
        fs::write(&a_jpg, b"jpg").unwrap();

        let sources: HashSet<String> = [normalize_path_key(&a_png), normalize_path_key(&a_jpg)]
            .into_iter()
            .collect();
        let alloc = OutputPathAllocator::new(sources, HashMap::new());

        let cand = dir.path().join("a-zippix.webp");
        let (p1, r1) = alloc.allocate(&a_png, cand.clone(), false);
        let (p2, r2) = alloc.allocate(&a_jpg, cand, false);
        assert_eq!(p1, dir.path().join("a-zippix.webp"));
        assert!(!r1);
        assert_eq!(p2, dir.path().join("a-zippix (1).webp"));
        assert!(r2);
    }

    #[test]
    fn remove_old_original_never_deletes_same_file() {
        let dir = TempDir::new().unwrap();
        let img = dir.path().join("IMG_001.JPG");
        fs::write(&img, b"data").unwrap();

        // Pass same path (and lowercase variant on case-insensitive FS)
        remove_old_original_desktop(&img, &img);
        assert!(img.exists(), "same-file guard must keep file intact");
    }

    #[test]
    fn allocator_reuses_own_previous_collision_output_stably() {
        let dir = TempDir::new().unwrap();
        let a_gif = dir.path().join("a.gif");
        let a_jpg = dir.path().join("a.jpg");
        let a_1_jpg = dir.path().join("a (1).jpg");
        fs::write(&a_gif, b"gif").unwrap();
        fs::write(&a_jpg, b"jpg").unwrap();
        fs::write(&a_1_jpg, b"prev-converted").unwrap();

        let sources: HashSet<String> = [normalize_path_key(&a_gif), normalize_path_key(&a_jpg)]
            .into_iter()
            .collect();
        let mut known = HashMap::new();
        known.insert(normalize_path_key(&a_gif), normalize_path_key(&a_1_jpg));
        let alloc = OutputPathAllocator::new(sources, known);

        let (p1, r1) = alloc.allocate(&a_jpg, a_jpg.clone(), true);
        assert_eq!(p1, a_jpg);
        assert!(!r1);

        let (p2, r2) = alloc.allocate(&a_gif, dir.path().join("a.jpg"), true);
        assert_eq!(p2, a_1_jpg);
        assert!(r2);
    }
}
