use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

use clap::{Parser, ValueEnum};
use rayon::prelude::*;
use tempfile::NamedTempFile;
use walkdir::WalkDir;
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

#[derive(Parser, Debug)]
#[command(name = "zippix", version, about = "Zippix (疾压) — High-speed batch image compressor")]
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

    /// Output directory (default: same folder as input)
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Filename suffix when saving to same/custom directory
    #[arg(long, default_value = "-zippix")]
    suffix: String,

    /// Overwrite original files atomically
    #[arg(long)]
    overwrite: bool,

    /// Number of worker threads (0 = auto)
    #[arg(short = 'j', long, default_value_t = 0)]
    threads: usize,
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

fn collect_files(inputs: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for input in inputs {
        if input.is_file() {
            files.push(input.clone());
        } else if input.is_dir() {
            for entry in WalkDir::new(input).into_iter().filter_map(Result::ok) {
                if !entry.file_type().is_file() {
                    continue;
                }
                let path = entry.path();
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if ImageFormat::from_extension(ext).is_some() {
                        files.push(path.to_path_buf());
                    }
                }
            }
        }
    }
    files
}

fn write_atomic(target: &Path, data: &[u8]) -> std::io::Result<()> {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let mut tmp = NamedTempFile::new_in(parent)?;
    use std::io::Write;
    tmp.write_all(data)?;
    tmp.as_file().sync_all()?;
    tmp.persist(target).map_err(|e| e.error)?;
    Ok(())
}

fn resolve_output_path(
    input: &Path,
    out_fmt: ImageFormat,
    output_dir: Option<&Path>,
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

    if overwrite {
        return input.with_extension(new_ext);
    }

    let dir = output_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| input.parent().unwrap_or_else(|| Path::new(".")).to_path_buf());
    let same_ext = orig_ext == new_ext || (orig_ext == "jpeg" && new_ext == "jpg");
    let effective_suffix = if same_ext && suffix.is_empty() && output_dir.is_none() {
        "-zippix"
    } else {
        suffix
    };
    dir.join(format!("{stem}{effective_suffix}.{new_ext}"))
}

fn main() {
    let args = Args::parse();
    let files = collect_files(&args.inputs);
    if files.is_empty() {
        eprintln!("未找到可处理的图片文件");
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
        preserve_exif: false,
    };

    let started = Instant::now();
    let total_in = AtomicU64::new(0);
    let total_out = AtomicU64::new(0);
    let ok_count = AtomicUsize::new(0);
    let fail_count = AtomicUsize::new(0);

    files.par_iter().for_each(|path| {
        let item_start = Instant::now();
        let data = match fs::read(path) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("[失败] {} — 读取失败: {e}", path.display());
                fail_count.fetch_add(1, Ordering::Relaxed);
                return;
            }
        };
        let in_len = data.len() as u64;
        let file_name = path.file_name().and_then(|s| s.to_str());
        match compress_bytes(&data, file_name, &opts) {
            Ok(outcome) => {
                let out_path = resolve_output_path(
                    path,
                    outcome.output_format,
                    args.output.as_deref(),
                    &args.suffix,
                    args.overwrite,
                );
                if let Err(e) = write_atomic(&out_path, &outcome.bytes) {
                    eprintln!("[失败] {} — 写入失败: {e}", out_path.display());
                    fail_count.fetch_add(1, Ordering::Relaxed);
                    return;
                }
                if args.overwrite && out_path != *path {
                    let _ = fs::remove_file(path);
                }
                let out_len = outcome.bytes.len() as u64;
                total_in.fetch_add(in_len, Ordering::Relaxed);
                total_out.fetch_add(out_len, Ordering::Relaxed);
                ok_count.fetch_add(1, Ordering::Relaxed);

                let pct = if in_len > 0 {
                    (1.0 - (out_len as f64 / in_len as f64)) * 100.0
                } else {
                    0.0
                };
                let tag = if outcome.skipped_no_savings {
                    "最优"
                } else {
                    "完成"
                };
                println!(
                    "[{tag}] {} -> {} | {} -> {} ({:+.1}%) | {}x{} | {} ms",
                    path.file_name().and_then(|s| s.to_str()).unwrap_or(""),
                    out_path.file_name().and_then(|s| s.to_str()).unwrap_or(""),
                    format_bytes(in_len),
                    format_bytes(out_len),
                    -pct,
                    outcome.output_width,
                    outcome.output_height,
                    item_start.elapsed().as_millis(),
                );
            }
            Err(e) => {
                eprintln!("[失败] {} — {e}", path.display());
                fail_count.fetch_add(1, Ordering::Relaxed);
            }
        }
    });

    let elapsed = started.elapsed();
    let tin = total_in.load(Ordering::Relaxed);
    let tout = total_out.load(Ordering::Relaxed);
    let saved_pct = if tin > 0 {
        (1.0 - (tout as f64 / tin as f64)) * 100.0
    } else {
        0.0
    };
    println!(
        "\n总计：成功 {} / 失败 {} | {} -> {}（节省 {:.1}%）| 耗时 {:.2} s",
        ok_count.load(Ordering::Relaxed),
        fail_count.load(Ordering::Relaxed),
        format_bytes(tin),
        format_bytes(tout),
        saved_pct,
        elapsed.as_secs_f64(),
    );
}
