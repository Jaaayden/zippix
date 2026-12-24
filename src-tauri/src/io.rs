use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;
use zippix_core::ImageFormat;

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

    if mode == "overwrite" {
        return original_path.with_extension(new_ext);
    }

    let same_ext = orig_ext == new_ext || (orig_ext == "jpeg" && new_ext == "jpg");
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
    let effective_suffix = if same_ext && suffix.is_empty() {
        "-zippix"
    } else {
        suffix
    };
    let parent = original_path.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!("{stem}{effective_suffix}.{new_ext}"))
}

pub fn make_unique_path(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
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
    for idx in 1..10000 {
        let candidate = if ext.is_empty() {
            parent.join(format!("{stem} ({idx})"))
        } else {
            parent.join(format!("{stem} ({idx}).{ext}"))
        };
        if !candidate.exists() {
            return candidate;
        }
    }
    path
}
