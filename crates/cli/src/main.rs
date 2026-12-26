use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use clap::{Parser, ValueEnum};
use rayon::prelude::*;
use serde::Serialize;
use tempfile::NamedTempFile;
use walkdir::{DirEntry, WalkDir};
use zippix_core::{
    compress_bytes, CompressOptions, CompressionMode, ImageFormat, ResizeMode, ResizeOptions,
    TargetFormat,
};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliFormat {
    Original,
    Webp,
    Avif,
    Png,
    Jpg,
    Heic,
}

impl From<CliFormat> for TargetFormat {
    fn from(value: CliFormat) -> Self {
        match value {
            CliFormat::Original => TargetFormat::Original,
            CliFormat::Webp => TargetFormat::Webp,
            CliFormat::Avif => TargetFormat::Avif,
            CliFormat::Png => TargetFormat::Png,
            CliFormat::Jpg => TargetFormat::Jpeg,
            CliFormat::Heic => TargetFormat::Heic,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliFit {
    Contain,
    Stretch,
    Crop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum CliLang {
    En,
    Zh,
}

#[derive(Parser, Debug)]
#[command(
    name = "zippix",
    version,
    about = "Zippix — Fast, lightweight, 100% local batch image compressor & converter"
)]
struct Args {
    /// Input files or directories
    #[arg(required = true)]
    inputs: Vec<PathBuf>,

    /// Compression strength (0 = convert only / lossless, 10 = maximum compression)
    #[arg(short, long, default_value_t = 2, value_parser = clap::value_parser!(u8).range(0..=10))]
    strength: u8,

    /// Target maximum file size in KB (overrides --strength)
    #[arg(long)]
    target_kb: Option<u64>,

    /// Target output format
    #[arg(short, long, value_enum, default_value_t = CliFormat::Original)]
    format: CliFormat,

    /// Output width in pixels
    #[arg(short = 'W', long)]
    width: Option<u32>,

    /// Output height in pixels
    #[arg(short = 'H', long)]
    height: Option<u32>,

    /// Resize mode when both width and height are provided
    #[arg(long, value_enum, default_value_t = CliFit::Contain)]
    fit: CliFit,

    /// Output directory (default: same folder as input; mirrors subdirectories unless --flatten)
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Flatten subdirectory structure when writing into --output
    #[arg(long)]
    flatten: bool,

    /// Filename suffix when saving to same/custom directory
    #[arg(long, default_value = "-zippix", allow_hyphen_values = true)]
    suffix: String,

    /// Overwrite original files atomically
    #[arg(long)]
    overwrite: bool,

    /// Preserve EXIF metadata (orientation is automatically normalized to 1)
    #[arg(long)]
    preserve_exif: bool,

    /// Strip embedded ICC color profiles (profiles are kept by default for color accuracy)
    #[arg(long)]
    strip_icc: bool,

    /// Number of worker threads (0 = auto)
    #[arg(short = 'j', long, default_value_t = 0)]
    threads: usize,

    /// Output structured JSON summary to stdout
    #[arg(long)]
    json: bool,

    /// Output language (overrides ZIPPIX_LANG; defaults to en)
    #[arg(long, value_enum)]
    lang: Option<CliLang>,
}

#[derive(Debug, Clone)]
struct CollectedFile {
    path: PathBuf,
    rel_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct JsonItemResult {
    input: String,
    output: Option<String>,
    status: &'static str, // "done" | "skipped" | "error"
    input_bytes: u64,
    output_bytes: Option<u64>,
    saved_bytes: Option<i64>,
    saved_percent: Option<f64>,
    input_format: Option<ImageFormat>,
    output_format: Option<ImageFormat>,
    width: Option<u32>,
    height: Option<u32>,
    elapsed_ms: u64,
    note: Option<String>,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct JsonSummary {
    ok: usize,
    skipped: usize,
    failed: usize,
    total_input_bytes: u64,
    total_output_bytes: u64,
    saved_bytes: i64,
    saved_percent: f64,
    elapsed_ms: u64,
    items: Vec<JsonItemResult>,
}

fn resolve_lang(flag: Option<CliLang>, env_val: Option<&str>) -> CliLang {
    if let Some(l) = flag {
        return l;
    }
    match env_val.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("zh" | "zh-cn" | "zh_cn" | "cn") => CliLang::Zh,
        _ => CliLang::En,
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn should_skip_dir(entry: &DirEntry) -> bool {
    if entry.depth() == 0 || !entry.file_type().is_dir() {
        return false;
    }
    let Some(name) = entry.file_name().to_str() else {
        return false;
    };
    name.starts_with('.')
        || matches!(name, "node_modules" | "target" | "__MACOSX" | "__pycache__")
}

fn collect_files(inputs: &[PathBuf]) -> Vec<CollectedFile> {
    let dir_count = inputs.iter().filter(|p| p.is_dir()).count();
    let mut seen: HashSet<String> = HashSet::new();
    let mut files = Vec::new();
    for input in inputs {
        if input.is_file() {
            if !seen.insert(normalize_path_key(input)) {
                continue;
            }
            files.push(CollectedFile {
                path: input.clone(),
                rel_path: None,
            });
        } else if input.is_dir() {
            let base_name = if dir_count > 1 {
                input.file_name().map(PathBuf::from)
            } else {
                None
            };
            let walker = WalkDir::new(input)
                .into_iter()
                .filter_entry(|e| !should_skip_dir(e));
            for entry in walker.filter_map(Result::ok) {
                if !entry.file_type().is_file() {
                    continue;
                }
                let path = entry.path();
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if ImageFormat::from_extension(ext).is_some() {
                        if !seen.insert(normalize_path_key(path)) {
                            continue;
                        }
                        let stripped = path.strip_prefix(input).ok().map(PathBuf::from);
                        let rel_path = match (&base_name, stripped) {
                            (Some(base), Some(rp)) => Some(base.join(rp)),
                            (None, Some(rp)) => Some(rp),
                            _ => None,
                        };
                        files.push(CollectedFile {
                            path: path.to_path_buf(),
                            rel_path,
                        });
                    }
                }
            }
        }
    }
    files
}

fn canonicalize_for_key(path: &Path) -> PathBuf {
    if let Ok(canon) = fs::canonicalize(path) {
        return canon;
    }
    let parent = path
        .parent()
        .map(|p| if p.as_os_str().is_empty() { Path::new(".") } else { p })
        .unwrap_or_else(|| Path::new("."));
    if let (Ok(canon_parent), Some(name)) = (fs::canonicalize(parent), path.file_name()) {
        return canon_parent.join(name);
    }
    path.to_path_buf()
}

fn normalize_path_key(path: &Path) -> String {
    let key_path = canonicalize_for_key(path);
    #[cfg(target_os = "windows")]
    {
        let raw = key_path.to_string_lossy().replace('/', "\\");
        let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
        stripped.to_lowercase()
    }
    #[cfg(target_os = "macos")]
    {
        key_path.to_string_lossy().to_lowercase()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        key_path.to_string_lossy().to_string()
    }
}

fn is_same_file_or_path(a: &Path, b: &Path) -> bool {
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

fn make_unique_path_avoiding(
    path: PathBuf,
    reserved: &HashSet<String>,
    batch_source_keys: &HashSet<String>,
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
        if !reserved.contains(&key) && !batch_source_keys.contains(&key) && !candidate.exists() {
            return candidate;
        }
    }
    path
}

struct OutputPathAllocator {
    reserved: Mutex<HashSet<String>>,
    batch_source_keys: HashSet<String>,
}

impl OutputPathAllocator {
    fn new(batch_source_keys: HashSet<String>) -> Self {
        Self {
            reserved: Mutex::new(HashSet::new()),
            batch_source_keys,
        }
    }

    fn allocate(&self, orig_path: &Path, candidate: PathBuf, is_overwrite: bool) -> (PathBuf, bool) {
        let mut reserved = self.reserved.lock().unwrap_or_else(|e| e.into_inner());
        let orig_key = normalize_path_key(orig_path);
        let cand_key = normalize_path_key(&candidate);

        if is_overwrite && cand_key == orig_key {
            if !reserved.contains(&cand_key) {
                reserved.insert(cand_key);
                return (candidate, false);
            }
            let unique = make_unique_path_avoiding(candidate, &reserved, &self.batch_source_keys);
            reserved.insert(normalize_path_key(&unique));
            return (unique, true);
        }

        let collides = if is_overwrite {
            reserved.contains(&cand_key)
                || self.batch_source_keys.contains(&cand_key)
                || (candidate.exists()
                    && !same_file::is_same_file(&candidate, orig_path).unwrap_or(false))
        } else {
            cand_key == orig_key
                || reserved.contains(&cand_key)
                || self.batch_source_keys.contains(&cand_key)
                || candidate.exists()
        };

        if collides {
            let unique = make_unique_path_avoiding(candidate, &reserved, &self.batch_source_keys);
            reserved.insert(normalize_path_key(&unique));
            (unique, true)
        } else {
            reserved.insert(cand_key);
            (candidate, false)
        }
    }
}

fn append_note(slot: &mut Option<String>, msg: impl Into<String>) {
    let text = msg.into();
    match slot {
        Some(existing) if !existing.is_empty() => {
            existing.push_str("; ");
            existing.push_str(&text);
        }
        _ => *slot = Some(text),
    }
}

fn write_atomic(target: &Path, data: &[u8]) -> std::io::Result<()> {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let mut tmp = NamedTempFile::new_in(parent)?;
    tmp.write_all(data)?;
    tmp.as_file().sync_all()?;
    tmp.persist(target).map_err(|e| e.error)?;
    Ok(())
}

fn resolve_output_path(
    input: &Path,
    rel_path: Option<&Path>,
    out_fmt: ImageFormat,
    output_dir: Option<&Path>,
    flatten: bool,
    suffix: &str,
    overwrite: bool,
) -> PathBuf {
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    let orig_ext = input
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let new_ext = out_fmt.extension();

    let same_format_ext = orig_ext == new_ext
        || (orig_ext == "jpeg" && new_ext == "jpg")
        || (orig_ext == "heif" && new_ext == "heic");

    if overwrite {
        if same_format_ext {
            return input.to_path_buf();
        }
        return input.with_extension(new_ext);
    }

    let effective_suffix = if same_format_ext && suffix.is_empty() && output_dir.is_none() {
        "-zippix"
    } else {
        suffix
    };

    let dir = match output_dir {
        Some(base) => {
            if !flatten {
                if let Some(rel) = rel_path {
                    if let Some(parent) = rel.parent() {
                        if !parent.as_os_str().is_empty() {
                            base.join(parent)
                        } else {
                            base.to_path_buf()
                        }
                    } else {
                        base.to_path_buf()
                    }
                } else {
                    base.to_path_buf()
                }
            } else {
                base.to_path_buf()
            }
        }
        None => input
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf(),
    };

    dir.join(format!("{stem}{effective_suffix}.{new_ext}"))
}

fn main() {
    let args = Args::parse();
    let env_lang = std::env::var("ZIPPIX_LANG").ok();
    let lang = resolve_lang(args.lang, env_lang.as_deref());
    let is_zh = lang == CliLang::Zh;

    let files = collect_files(&args.inputs);
    if files.is_empty() {
        if args.json {
            let empty = JsonSummary {
                ok: 0,
                skipped: 0,
                failed: 0,
                total_input_bytes: 0,
                total_output_bytes: 0,
                saved_bytes: 0,
                saved_percent: 0.0,
                elapsed_ms: 0,
                items: Vec::new(),
            };
            println!(
                "{}",
                serde_json::to_string_pretty(&empty).unwrap_or_default()
            );
        } else {
            eprintln!(
                "{}",
                if is_zh {
                    "未找到可处理的图片文件"
                } else {
                    "No supported image files found"
                }
            );
        }
        std::process::exit(1);
    }

    if args.threads > 0 {
        let _ = rayon::ThreadPoolBuilder::new()
            .num_threads(args.threads)
            .build_global();
    }

    let keep_aspect = matches!(args.fit, CliFit::Contain);
    let resize_mode = match args.fit {
        CliFit::Contain => ResizeMode::Contain,
        CliFit::Stretch => ResizeMode::Stretch,
        CliFit::Crop => ResizeMode::Crop,
    };

    let mode = if let Some(kb) = args.target_kb {
        CompressionMode::TargetSize {
            max_bytes: kb.saturating_mul(1024),
        }
    } else {
        CompressionMode::Strength {
            value: args.strength,
        }
    };

    let opts = CompressOptions {
        resize: ResizeOptions {
            width: args.width,
            height: args.height,
            keep_aspect_ratio: keep_aspect,
            mode: resize_mode,
        },
        mode,
        target_format: args.format.into(),
        preserve_exif: args.preserve_exif,
        preserve_icc: !args.strip_icc,
    };

    let batch_source_keys: HashSet<String> = files
        .iter()
        .map(|f| normalize_path_key(&f.path))
        .collect();
    let allocator = OutputPathAllocator::new(batch_source_keys);

    let started = Instant::now();
    let total_in = AtomicU64::new(0);
    let total_out = AtomicU64::new(0);
    let ok_count = AtomicUsize::new(0);
    let skip_count = AtomicUsize::new(0);
    let fail_count = AtomicUsize::new(0);
    let json_items: Mutex<Vec<JsonItemResult>> = Mutex::new(Vec::with_capacity(files.len()));

    files.par_iter().for_each(|entry| {
        let path = &entry.path;
        let item_start = Instant::now();
        let data = match fs::read(path) {
            Ok(d) => d,
            Err(e) => {
                let err_msg = if is_zh {
                    format!("读取失败: {e}")
                } else {
                    format!("Read failed: {e}")
                };
                if args.json {
                    if let Ok(mut list) = json_items.lock() {
                        list.push(JsonItemResult {
                            input: path.to_string_lossy().to_string(),
                            output: None,
                            status: "error",
                            input_bytes: 0,
                            output_bytes: None,
                            saved_bytes: None,
                            saved_percent: None,
                            input_format: None,
                            output_format: None,
                            width: None,
                            height: None,
                            elapsed_ms: item_start.elapsed().as_millis() as u64,
                            note: None,
                            error: Some(err_msg),
                        });
                    }
                } else {
                    let tag = if is_zh { "失败" } else { "ERR" };
                    eprintln!("[{tag}] {} — {err_msg}", path.display());
                }
                fail_count.fetch_add(1, Ordering::Relaxed);
                return;
            }
        };
        let in_len = data.len() as u64;
        let file_name = path.file_name().and_then(|s| s.to_str());
        match compress_bytes(&data, file_name, &opts) {
            Ok(mut outcome) => {
                let candidate = resolve_output_path(
                    path,
                    entry.rel_path.as_deref(),
                    outcome.output_format,
                    args.output.as_deref(),
                    args.flatten,
                    &args.suffix,
                    args.overwrite,
                );
                let (out_path, renamed_collision) =
                    allocator.allocate(path, candidate, args.overwrite);
                if renamed_collision {
                    let out_name = out_path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("output");
                    append_note(
                        &mut outcome.note,
                        format!("Saved as {out_name} to avoid overwriting existing file"),
                    );
                }

                let same_as_orig = is_same_file_or_path(&out_path, path);
                let skip_disk_write = args.overwrite && outcome.skipped_no_savings && same_as_orig;

                if !skip_disk_write {
                    if let Err(e) = write_atomic(&out_path, &outcome.bytes) {
                        let err_msg = if is_zh {
                            format!("写入失败: {e}")
                        } else {
                            format!("Write failed: {e}")
                        };
                        if args.json {
                            if let Ok(mut list) = json_items.lock() {
                                list.push(JsonItemResult {
                                    input: path.to_string_lossy().to_string(),
                                    output: Some(out_path.to_string_lossy().to_string()),
                                    status: "error",
                                    input_bytes: in_len,
                                    output_bytes: None,
                                    saved_bytes: None,
                                    saved_percent: None,
                                    input_format: Some(outcome.input_format),
                                    output_format: Some(outcome.output_format),
                                    width: Some(outcome.output_width),
                                    height: Some(outcome.output_height),
                                    elapsed_ms: item_start.elapsed().as_millis() as u64,
                                    note: outcome.note,
                                    error: Some(err_msg),
                                });
                            }
                        } else {
                            let tag = if is_zh { "失败" } else { "ERR" };
                            eprintln!("[{tag}] {} — {err_msg}", out_path.display());
                        }
                        fail_count.fetch_add(1, Ordering::Relaxed);
                        return;
                    }
                    if args.overwrite && !same_as_orig && out_path.exists() {
                        let _ = fs::remove_file(path);
                    }
                }
                let out_len = outcome.bytes.len() as u64;
                total_in.fetch_add(in_len, Ordering::Relaxed);
                total_out.fetch_add(out_len, Ordering::Relaxed);
                let elapsed_ms = item_start.elapsed().as_millis() as u64;
                let saved_bytes = in_len as i64 - out_len as i64;
                let saved_pct = if in_len > 0 {
                    (saved_bytes as f64 / in_len as f64) * 100.0
                } else {
                    0.0
                };
                if outcome.skipped_no_savings {
                    skip_count.fetch_add(1, Ordering::Relaxed);
                } else {
                    ok_count.fetch_add(1, Ordering::Relaxed);
                }

                if args.json {
                    if let Ok(mut list) = json_items.lock() {
                        list.push(JsonItemResult {
                            input: path.to_string_lossy().to_string(),
                            output: Some(out_path.to_string_lossy().to_string()),
                            status: if outcome.skipped_no_savings {
                                "skipped"
                            } else {
                                "done"
                            },
                            input_bytes: in_len,
                            output_bytes: Some(out_len),
                            saved_bytes: Some(saved_bytes),
                            saved_percent: Some((saved_pct * 10.0).round() / 10.0),
                            input_format: Some(outcome.input_format),
                            output_format: Some(outcome.output_format),
                            width: Some(outcome.output_width),
                            height: Some(outcome.output_height),
                            elapsed_ms,
                            note: outcome.note,
                            error: None,
                        });
                    }
                } else {
                    let tag = match (outcome.skipped_no_savings, is_zh) {
                        (true, true) => "最优",
                        (false, true) => "完成",
                        (true, false) => "OPT",
                        (false, false) => "OK",
                    };
                    println!(
                        "[{tag}] {} -> {} | {} -> {} ({:+.1}%) | {}x{} | {} ms",
                        path.file_name().and_then(|s| s.to_str()).unwrap_or(""),
                        out_path.file_name().and_then(|s| s.to_str()).unwrap_or(""),
                        format_bytes(in_len),
                        format_bytes(out_len),
                        -saved_pct,
                        outcome.output_width,
                        outcome.output_height,
                        elapsed_ms,
                    );
                }
            }
            Err(e) => {
                let err_msg = e.to_string();
                if args.json {
                    if let Ok(mut list) = json_items.lock() {
                        list.push(JsonItemResult {
                            input: path.to_string_lossy().to_string(),
                            output: None,
                            status: "error",
                            input_bytes: in_len,
                            output_bytes: None,
                            saved_bytes: None,
                            saved_percent: None,
                            input_format: None,
                            output_format: None,
                            width: None,
                            height: None,
                            elapsed_ms: item_start.elapsed().as_millis() as u64,
                            note: None,
                            error: Some(err_msg),
                        });
                    }
                } else {
                    let tag = if is_zh { "失败" } else { "ERR" };
                    eprintln!("[{tag}] {} — {err_msg}", path.display());
                }
                fail_count.fetch_add(1, Ordering::Relaxed);
            }
        }
    });

    let elapsed = started.elapsed();
    let tin = total_in.load(Ordering::Relaxed);
    let tout = total_out.load(Ordering::Relaxed);
    let ok = ok_count.load(Ordering::Relaxed);
    let skipped = skip_count.load(Ordering::Relaxed);
    let failed = fail_count.load(Ordering::Relaxed);
    let saved_bytes = tin as i64 - tout as i64;
    let saved_pct = if tin > 0 {
        (saved_bytes as f64 / tin as f64) * 100.0
    } else {
        0.0
    };

    if args.json {
        let mut items = json_items.into_inner().unwrap_or_default();
        items.sort_by(|a, b| a.input.cmp(&b.input));
        let summary = JsonSummary {
            ok,
            skipped,
            failed,
            total_input_bytes: tin,
            total_output_bytes: tout,
            saved_bytes,
            saved_percent: (saved_pct * 10.0).round() / 10.0,
            elapsed_ms: elapsed.as_millis() as u64,
            items,
        };
        println!(
            "{}",
            serde_json::to_string_pretty(&summary).unwrap_or_default()
        );
    } else if is_zh {
        println!(
            "\n总计：完成 {} / 最优 {} / 失败 {} | {} -> {}（节省 {:.1}%）| 耗时 {:.2} s",
            ok,
            skipped,
            failed,
            format_bytes(tin),
            format_bytes(tout),
            saved_pct,
            elapsed.as_secs_f64(),
        );
    } else {
        println!(
            "\nTotal: {} done / {} optimal / {} failed | {} -> {} (saved {:.1}%) | {:.2} s",
            ok,
            skipped,
            failed,
            format_bytes(tin),
            format_bytes(tout),
            saved_pct,
            elapsed.as_secs_f64(),
        );
    }

    if failed > 0 {
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_lang_priority() {
        assert_eq!(resolve_lang(None, None), CliLang::En);
        assert_eq!(resolve_lang(None, Some("zh")), CliLang::Zh);
        assert_eq!(resolve_lang(None, Some("zh-CN")), CliLang::Zh);
        assert_eq!(resolve_lang(None, Some("en")), CliLang::En);
        assert_eq!(resolve_lang(Some(CliLang::En), Some("zh")), CliLang::En);
        assert_eq!(resolve_lang(Some(CliLang::Zh), Some("en")), CliLang::Zh);
    }

    #[test]
    fn resolve_output_preserves_subdirs_unless_flattened() {
        let input = Path::new("/photos/sub/nested/cat.png");
        let rel = Path::new("sub/nested/cat.png");
        let out_dir = Path::new("/out");

        let preserved = resolve_output_path(
            input,
            Some(rel),
            ImageFormat::Webp,
            Some(out_dir),
            false,
            "-zippix",
            false,
        );
        assert_eq!(
            preserved,
            PathBuf::from("/out/sub/nested/cat-zippix.webp")
        );

        let flattened = resolve_output_path(
            input,
            Some(rel),
            ImageFormat::Webp,
            Some(out_dir),
            true,
            "-zippix",
            false,
        );
        assert_eq!(flattened, PathBuf::from("/out/cat-zippix.webp"));

        let overwritten = resolve_output_path(
            input,
            Some(rel),
            ImageFormat::Webp,
            Some(out_dir),
            false,
            "-zippix",
            true,
        );
        assert_eq!(overwritten, PathBuf::from("/photos/sub/nested/cat.webp"));

        let same_ext_upper = resolve_output_path(
            Path::new("/photos/IMG_001.JPG"),
            None,
            ImageFormat::Jpeg,
            None,
            false,
            "-zippix",
            true,
        );
        assert_eq!(same_ext_upper, PathBuf::from("/photos/IMG_001.JPG"));

        let same_fmt_jpeg = resolve_output_path(
            Path::new("/photos/IMG_002.JPEG"),
            None,
            ImageFormat::Jpeg,
            None,
            false,
            "-zippix",
            true,
        );
        assert_eq!(same_fmt_jpeg, PathBuf::from("/photos/IMG_002.JPEG"));
    }

    #[test]
    fn cli_allocator_prevents_collisions() {
        let dir = tempfile::TempDir::new().unwrap();
        let a_gif = dir.path().join("a.gif");
        let a_jpg = dir.path().join("a.jpg");
        fs::write(&a_gif, b"gif").unwrap();
        fs::write(&a_jpg, b"jpg").unwrap();

        let sources: HashSet<String> = [normalize_path_key(&a_gif), normalize_path_key(&a_jpg)]
            .into_iter()
            .collect();
        let alloc = OutputPathAllocator::new(sources);

        let (p1, r1) = alloc.allocate(&a_jpg, a_jpg.clone(), true);
        let (p2, r2) = alloc.allocate(&a_gif, dir.path().join("a.jpg"), true);
        assert_eq!(p1, a_jpg);
        assert!(!r1);
        assert_eq!(p2, dir.path().join("a (1).jpg"));
        assert!(r2);
    }

    #[test]
    fn collect_files_deduplicates_overlapping_paths() {
        let dir = tempfile::TempDir::new().unwrap();
        let a = dir.path().join("a.png");
        let b = dir.path().join("b.jpg");
        fs::write(&a, b"png").unwrap();
        fs::write(&b, b"jpg").unwrap();

        let collected = collect_files(&[
            dir.path().to_path_buf(),
            a.clone(),
            dir.path().join(".").join("a.png"),
        ]);
        let mut names: Vec<String> = collected
            .into_iter()
            .map(|f| f.path.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        names.sort();
        assert_eq!(names, vec!["a.png", "b.jpg"]);
    }

    #[test]
    fn json_summary_serializes_camel_case() {
        let summary = JsonSummary {
            ok: 1,
            skipped: 0,
            failed: 0,
            total_input_bytes: 1000,
            total_output_bytes: 400,
            saved_bytes: 600,
            saved_percent: 60.0,
            elapsed_ms: 42,
            items: vec![JsonItemResult {
                input: "a.png".into(),
                output: Some("a-zippix.webp".into()),
                status: "done",
                input_bytes: 1000,
                output_bytes: Some(400),
                saved_bytes: Some(600),
                saved_percent: Some(60.0),
                input_format: Some(ImageFormat::Png),
                output_format: Some(ImageFormat::Webp),
                width: Some(100),
                height: Some(80),
                elapsed_ms: 42,
                note: None,
                error: None,
            }],
        };
        let val: serde_json::Value = serde_json::to_value(summary).unwrap();
        assert_eq!(val["totalInputBytes"], 1000);
        assert_eq!(val["items"][0]["savedPercent"], 60.0);
    }
}
