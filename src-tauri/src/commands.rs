use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use base64::Engine;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tempfile::TempDir;
use walkdir::{DirEntry, WalkDir};
use zippix_core::{
    compress_bytes, detect_format, make_thumbnail_jpeg, platform_capabilities, CompressOptions,
    DecodedImage, ImageFormat, ResizeMode, ResizeOptions,
};

use crate::io::{make_unique_path, resolve_output_path, write_atomic};

pub struct AppState {
    pub active_batches: Mutex<HashMap<String, Arc<AtomicBool>>>,
    pub backup_dir: Mutex<Option<TempDir>>,
    pub backups: Mutex<HashMap<PathBuf, PathBuf>>,
    pub pending_open_paths: Mutex<Vec<String>>,
    pub frontend_ready: AtomicBool,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            active_batches: Mutex::new(HashMap::new()),
            backup_dir: Mutex::new(None),
            backups: Mutex::new(HashMap::new()),
            pending_open_paths: Mutex::new(Vec::new()),
            frontend_ready: AtomicBool::new(false),
        }
    }

    pub fn ensure_backup(&self, original_path: &Path) -> Result<PathBuf, String> {
        let mut backups = self.backups.lock().map_err(|e| e.to_string())?;
        if let Some(existing) = backups.get(original_path) {
            if existing.exists() {
                return Ok(existing.clone());
            }
        }
        let mut dir_guard = self.backup_dir.lock().map_err(|e| e.to_string())?;
        if dir_guard.is_none() {
            *dir_guard =
                Some(TempDir::new().map_err(|e| format!("Failed to create backup dir: {e}"))?);
        }
        let dir = dir_guard.as_ref().unwrap().path();
        let file_name = format!(
            "bk_{}_{}",
            backups.len(),
            original_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("img")
        );
        let dst = dir.join(file_name);
        fs::copy(original_path, &dst).map_err(|e| format!("Failed to back up original file: {e}"))?;
        backups.insert(original_path.to_path_buf(), dst.clone());
        Ok(dst)
    }

    /// Returns `true` if the frontend is already ready to receive an emitted event,
    /// or `false` if paths were buffered until `take_pending_open_paths` is invoked.
    pub fn push_open_paths(&self, paths: Vec<String>) -> bool {
        if paths.is_empty() {
            return self.frontend_ready.load(Ordering::SeqCst);
        }
        let Ok(mut pending) = self.pending_open_paths.lock() else {
            return false;
        };
        if self.frontend_ready.load(Ordering::SeqCst) {
            return true;
        }
        pending.extend(paths);
        false
    }

    pub fn take_open_paths_and_mark_ready(&self) -> Vec<String> {
        let Ok(mut pending) = self.pending_open_paths.lock() else {
            self.frontend_ready.store(true, Ordering::SeqCst);
            return Vec::new();
        };
        self.frontend_ready.store(true, Ordering::SeqCst);
        std::mem::take(&mut *pending)
    }

    pub fn clear_backups(&self) {
        if let Ok(mut b) = self.backups.lock() {
            b.clear();
        }
        if let Ok(mut d) = self.backup_dir.lock() {
            d.take();
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopCapabilities {
    pub heic_decode: bool,
    pub heic_encode: bool,
    pub animated_webp: bool,
    pub cpu_count: usize,
}

fn default_lang() -> String {
    "en".to_string()
}

fn default_theme() -> String {
    "system".to_string()
}

fn default_suffix() -> String {
    "-zippix".to_string()
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedCompressSettings {
    #[serde(default)]
    pub width: String,
    #[serde(default)]
    pub height: String,
    #[serde(default = "default_true")]
    pub keep_aspect_ratio: bool,
    #[serde(default = "default_resize_mode")]
    pub resize_mode: String,
    #[serde(default = "default_compression_kind")]
    pub compression_kind: String,
    #[serde(default = "default_strength")]
    pub strength: u8,
    #[serde(default = "default_target_size_value")]
    pub target_size_value: u64,
    #[serde(default = "default_target_size_unit")]
    pub target_size_unit: String,
    #[serde(default = "default_target_format")]
    pub target_format: String,
    #[serde(default = "default_save_mode")]
    pub save_mode: String,
    #[serde(default)]
    pub custom_dir: String,
    #[serde(default = "default_web_save_mode")]
    pub web_save_mode: String,
}

fn default_resize_mode() -> String {
    "stretch".to_string()
}
fn default_compression_kind() -> String {
    "strength".to_string()
}
fn default_strength() -> u8 {
    2
}
fn default_target_size_value() -> u64 {
    200
}
fn default_target_size_unit() -> String {
    "KB".to_string()
}
fn default_target_format() -> String {
    "original".to_string()
}
fn default_save_mode() -> String {
    "originalDir".to_string()
}
fn default_web_save_mode() -> String {
    "download".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default = "default_lang")]
    pub lang: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_suffix")]
    pub suffix: String,
    #[serde(default)]
    pub threads: usize,
    #[serde(default)]
    pub preserve_exif: bool,
    #[serde(default = "default_true")]
    pub preserve_icc: bool,
    #[serde(default = "default_true")]
    pub auto_check_update: bool,
    #[serde(default)]
    pub auto_download_update: bool,
    #[serde(default)]
    pub skipped_version: Option<String>,
    #[serde(default)]
    pub compress_settings: Option<SavedCompressSettings>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            lang: default_lang(),
            theme: default_theme(),
            suffix: default_suffix(),
            threads: 0,
            preserve_exif: false,
            preserve_icc: true,
            auto_check_update: true,
            auto_download_update: false,
            skipped_version: None,
            compress_settings: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedFile {
    pub path: String,
    pub name: String,
    pub relative_path: Option<String>,
    pub size: u64,
    pub format: ImageFormat,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchTaskInput {
    pub id: String,
    pub path: String,
    pub name: String,
    pub relative_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopOutputConfig {
    pub mode: String, // "originalDir" | "overwrite" | "customDir"
    pub custom_dir: Option<String>,
    pub suffix: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", content = "data", rename_all = "camelCase")]
pub enum BatchEvent {
    Started {
        id: String,
    },
    Completed {
        id: String,
        #[serde(rename = "outputPath")]
        output_path: String,
        #[serde(rename = "outputName")]
        output_name: String,
        #[serde(rename = "outputSize")]
        output_size: u64,
        #[serde(rename = "outputFormat")]
        output_format: ImageFormat,
        #[serde(rename = "originalWidth")]
        original_width: u32,
        #[serde(rename = "originalHeight")]
        original_height: u32,
        #[serde(rename = "outputWidth")]
        output_width: u32,
        #[serde(rename = "outputHeight")]
        output_height: u32,
        #[serde(rename = "elapsedMs")]
        elapsed_ms: u64,
        #[serde(rename = "skippedNoSavings")]
        skipped_no_savings: bool,
        note: Option<String>,
    },
    Failed {
        id: String,
        error: String,
    },
    Cancelled {
        id: String,
    },
    Finished {
        #[serde(rename = "batchId")]
        batch_id: String,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResponse {
    pub original_data_url: String,
    pub compressed_data_url: String,
}

fn settings_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Failed to resolve config dir: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create config dir: {e}"))?;
    Ok(dir.join("settings.json"))
}

#[tauri::command]
pub fn get_capabilities() -> DesktopCapabilities {
    let caps = platform_capabilities();
    let cpu_count = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    DesktopCapabilities {
        heic_decode: caps.heic_decode,
        heic_encode: caps.heic_encode,
        animated_webp: caps.animated_webp,
        cpu_count,
    }
}

#[tauri::command]
pub fn load_settings(app: AppHandle) -> AppSettings {
    let Ok(path) = settings_file_path(&app) else {
        return AppSettings::default();
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: AppSettings) -> Result<(), String> {
    let path = settings_file_path(&app)?;
    let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    write_atomic(&path, json.as_bytes(), true)
        .map_err(|e| format!("Failed to save settings: {e}"))
}

fn should_skip_entry(entry: &DirEntry) -> bool {
    if entry.depth() == 0 || !entry.file_type().is_dir() {
        return false;
    }
    let Some(name) = entry.file_name().to_str() else {
        return false;
    };
    name.starts_with('.')
        || matches!(name, "node_modules" | "target" | "__MACOSX" | "__pycache__")
}

fn scan_paths_sync(paths: Vec<String>) -> Vec<ScannedFile> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    for raw in paths {
        let root = PathBuf::from(&raw);
        if root.is_file() {
            let Some(ext) = root.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            let Some(format) = ImageFormat::from_extension(ext) else {
                continue;
            };
            if seen.insert(root.clone()) {
                let size = fs::metadata(&root).map(|m| m.len()).unwrap_or(0);
                let name = root
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("image")
                    .to_string();
                out.push(ScannedFile {
                    path: root.to_string_lossy().to_string(),
                    name,
                    relative_path: None,
                    size,
                    format,
                });
            }
        } else if root.is_dir() {
            let base_name = root.file_name().and_then(|s| s.to_str()).unwrap_or("");
            let walker = WalkDir::new(&root)
                .sort_by_file_name()
                .into_iter()
                .filter_entry(|e| !should_skip_entry(e));
            for entry in walker.filter_map(Result::ok) {
                if !entry.file_type().is_file() {
                    continue;
                }
                let path_ref = entry.path();
                let Some(ext) = path_ref.extension().and_then(|e| e.to_str()) else {
                    continue;
                };
                let Some(format) = ImageFormat::from_extension(ext) else {
                    continue;
                };
                let p = path_ref.to_path_buf();
                if !seen.insert(p.clone()) {
                    continue;
                }
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                let name = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("image")
                    .to_string();
                let rel = p.strip_prefix(&root).ok().map(|rp| {
                    if base_name.is_empty() {
                        rp.to_string_lossy().to_string()
                    } else {
                        Path::new(base_name)
                            .join(rp)
                            .to_string_lossy()
                            .to_string()
                    }
                });
                out.push(ScannedFile {
                    path: p.to_string_lossy().to_string(),
                    name,
                    relative_path: rel,
                    size,
                    format,
                });
            }
        }
    }

    out
}

#[tauri::command]
pub async fn scan_paths(paths: Vec<String>) -> Result<Vec<ScannedFile>, String> {
    tauri::async_runtime::spawn_blocking(move || scan_paths_sync(paths))
        .await
        .map_err(|e| format!("Directory scan task failed: {e}"))
}

#[tauri::command]
pub fn take_pending_open_paths(state: State<'_, AppState>) -> Vec<String> {
    state.take_open_paths_and_mark_ready()
}

#[tauri::command]
pub fn cancel_batch(state: State<'_, AppState>, batch_id: String) {
    if let Ok(map) = state.active_batches.lock() {
        if let Some(flag) = map.get(&batch_id) {
            flag.store(true, Ordering::SeqCst);
        }
    }
}

#[tauri::command]
pub fn clear_session_backups(state: State<'_, AppState>) {
    state.clear_backups();
}

#[tauri::command]
pub async fn compress_batch(
    state: State<'_, AppState>,
    batch_id: String,
    tasks: Vec<BatchTaskInput>,
    options: CompressOptions,
    output_config: DesktopOutputConfig,
    threads: usize,
    on_event: Channel<BatchEvent>,
) -> Result<(), String> {
    let cancel_flag = Arc::new(AtomicBool::new(false));
    {
        let mut map = state.active_batches.lock().map_err(|e| e.to_string())?;
        map.insert(batch_id.clone(), cancel_flag.clone());
    }

    let cpu_count = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let num_threads = if threads > 0 {
        threads.min(cpu_count.max(1) * 2)
    } else {
        cpu_count.saturating_sub(1).max(1)
    };

    // Prepare backups on overwrite mode before parallel processing
    let mut prepared_sources: Vec<(BatchTaskInput, PathBuf)> = Vec::with_capacity(tasks.len());
    for task in tasks {
        let orig = PathBuf::from(&task.path);
        let read_path = if output_config.mode == "overwrite" && orig.exists() {
            state.ensure_backup(&orig).unwrap_or(orig)
        } else {
            orig
        };
        prepared_sources.push((task, read_path));
    }

    let batch_id_clone = batch_id.clone();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(num_threads)
        .build()
        .map_err(|e| format!("Failed to initialize thread pool: {e}"))?;

    let durable_write = output_config.mode == "overwrite";
    let join_handle = tauri::async_runtime::spawn_blocking(move || {
        let next_idx = AtomicUsize::new(0);
        let worker_count = num_threads.min(prepared_sources.len().max(1));
        pool.install(|| {
            (0..worker_count).into_par_iter().for_each(|_| loop {
                let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                if idx >= prepared_sources.len() {
                    break;
                }
                let (task, read_path) = &prepared_sources[idx];
                if cancel_flag.load(Ordering::Relaxed) {
                    let _ = on_event.send(BatchEvent::Cancelled {
                        id: task.id.clone(),
                    });
                    continue;
                }
                let _ = on_event.send(BatchEvent::Started {
                    id: task.id.clone(),
                });
                let started = Instant::now();
                let data = match fs::read(read_path) {
                    Ok(d) => d,
                    Err(e) => {
                        let _ = on_event.send(BatchEvent::Failed {
                            id: task.id.clone(),
                            error: format!("Failed to read file: {e}"),
                        });
                        continue;
                    }
                };

                if cancel_flag.load(Ordering::Relaxed) {
                    let _ = on_event.send(BatchEvent::Cancelled {
                        id: task.id.clone(),
                    });
                    continue;
                }

                match compress_bytes(&data, Some(&task.name), &options) {
                    Ok(outcome) => {
                        let orig_path = Path::new(&task.path);
                        let custom_dir_path = output_config.custom_dir.as_deref().map(Path::new);
                        let mut out_path = resolve_output_path(
                            orig_path,
                            task.relative_path.as_deref(),
                            outcome.output_format,
                            &output_config.mode,
                            custom_dir_path,
                            &output_config.suffix,
                        );
                        if output_config.mode != "overwrite" && out_path == orig_path {
                            out_path = make_unique_path(out_path);
                        }

                        if let Err(e) = write_atomic(&out_path, &outcome.bytes, durable_write) {
                            let _ = on_event.send(BatchEvent::Failed {
                                id: task.id.clone(),
                                error: format!("Failed to write output file: {e}"),
                            });
                            continue;
                        }

                        if output_config.mode == "overwrite" && out_path != orig_path {
                            let _ = fs::remove_file(orig_path);
                        }

                        let output_name = out_path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("output")
                            .to_string();

                        let _ = on_event.send(BatchEvent::Completed {
                            id: task.id.clone(),
                            output_path: out_path.to_string_lossy().to_string(),
                            output_name,
                            output_size: outcome.bytes.len() as u64,
                            output_format: outcome.output_format,
                            original_width: outcome.original_width,
                            original_height: outcome.original_height,
                            output_width: outcome.output_width,
                            output_height: outcome.output_height,
                            elapsed_ms: started.elapsed().as_millis() as u64,
                            skipped_no_savings: outcome.skipped_no_savings,
                            note: outcome.note,
                        });
                    }
                    Err(e) => {
                        let _ = on_event.send(BatchEvent::Failed {
                            id: task.id.clone(),
                            error: e.to_string(),
                        });
                    }
                }
            });
        });

        let _ = on_event.send(BatchEvent::Finished {
            batch_id: batch_id_clone,
        });
    });

    let _ = join_handle.await;

    if let Ok(mut map) = state.active_batches.lock() {
        map.remove(&batch_id);
    }

    Ok(())
}

#[tauri::command]
pub fn reveal_in_folder(path: String) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .args(["-R", &path])
            .spawn()
            .map_err(|e| format!("Failed to open Finder: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(format!("/select,{}", path.replace('/', "\\")))
            .spawn()
            .map_err(|e| format!("Failed to open File Explorer: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        let p = Path::new(&path);
        let dir = p.parent().unwrap_or(p);
        Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Failed to open file manager: {e}"))?;
        Ok(())
    }
}

fn encode_data_url(bytes: &[u8], mime: &str) -> String {
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    format!("data:{mime};base64,{b64}")
}

const MAX_NATIVE_PREVIEW_BYTES: usize = 48 * 1024 * 1024;
const MAX_TRANSCODED_PREVIEW_DIM: u32 = 4096;

fn make_browser_safe_data_url(path: &Path) -> Result<String, String> {
    let raw = fs::read(path).map_err(|e| format!("Failed to read preview: {e}"))?;
    let name = path.file_name().and_then(|s| s.to_str());
    let fmt = detect_format(&raw, name).unwrap_or(ImageFormat::Png);

    let webview_native = matches!(
        fmt,
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::Webp | ImageFormat::Gif | ImageFormat::Svg
    );
    if webview_native && raw.len() <= MAX_NATIVE_PREVIEW_BYTES {
        return Ok(encode_data_url(&raw, fmt.mime_type()));
    }

    // HEIC, AVIF, or very large native files: decode and emit lossless fast PNG
    // so the comparison modal never distorts the original with lossy JPEG re-encoding.
    let (decoded, _) =
        zippix_core::decode_to_rgba(&raw, name).map_err(|e| format!("Failed to build preview: {e}"))?;
    let img = if decoded.width > MAX_TRANSCODED_PREVIEW_DIM
        || decoded.height > MAX_TRANSCODED_PREVIEW_DIM
    {
        let resize = ResizeOptions {
            width: Some(MAX_TRANSCODED_PREVIEW_DIM),
            height: Some(MAX_TRANSCODED_PREVIEW_DIM),
            keep_aspect_ratio: true,
            mode: ResizeMode::Contain,
        };
        zippix_core::resize::resize_image(&decoded, &resize)
            .map_err(|e| format!("Failed to resize preview: {e}"))?
    } else {
        decoded
    };
    encode_preview_image(&img)
}

fn encode_preview_image(img: &DecodedImage) -> Result<String, String> {
    let png = zippix_core::codecs::png::encode_rgba_fast_png(img)
        .map_err(|e| format!("Failed to encode lossless preview: {e}"))?;
    Ok(encode_data_url(&png, "image/png"))
}

const MAX_THUMBNAIL_SOURCE_BYTES: u64 = 40 * 1024 * 1024; // 40 MiB cap for list thumbnails

fn make_thumbnail_data_url(path: &Path, max_dim: u32) -> Result<Option<String>, String> {
    let meta = fs::metadata(path).map_err(|e| format!("Failed to read thumbnail info: {e}"))?;
    if meta.len() > MAX_THUMBNAIL_SOURCE_BYTES {
        return Ok(None);
    }

    let raw = fs::read(path).map_err(|e| format!("Failed to read thumbnail: {e}"))?;
    let name = path.file_name().and_then(|s| s.to_str());
    let fmt = detect_format(&raw, name).unwrap_or(ImageFormat::Png);

    if fmt == ImageFormat::Svg && raw.len() <= 64 * 1024 {
        return Ok(Some(encode_data_url(&raw, "image/svg+xml")));
    }
    if !matches!(fmt, ImageFormat::Heic | ImageFormat::Avif) && raw.len() <= 32 * 1024 {
        return Ok(Some(encode_data_url(&raw, fmt.mime_type())));
    }

    let thumb_jpg = make_thumbnail_jpeg(&raw, name, max_dim)
        .map_err(|e| format!("Failed to generate thumbnail: {e}"))?;
    Ok(Some(encode_data_url(&thumb_jpg, "image/jpeg")))
}

#[tauri::command]
pub async fn read_thumbnail(path: String, max_size: u32) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = Path::new(&path);
        if !p.exists() {
            return Ok(None);
        }
        make_thumbnail_data_url(p, max_size.clamp(48, 160))
    })
    .await
    .map_err(|e| format!("Thumbnail task failed: {e}"))?
}

#[tauri::command]
pub async fn read_preview_data(
    state: State<'_, AppState>,
    original_path: String,
    output_path: String,
) -> Result<PreviewResponse, String> {
    let orig = PathBuf::from(&original_path);
    let actual_orig = state
        .backups
        .lock()
        .ok()
        .and_then(|b| b.get(&orig).cloned())
        .filter(|p| p.exists())
        .unwrap_or(orig);
    let out = PathBuf::from(&output_path);
    tauri::async_runtime::spawn_blocking(move || {
        let original_data_url = make_browser_safe_data_url(&actual_orig)?;
        let compressed_data_url = make_browser_safe_data_url(&out)?;
        Ok(PreviewResponse {
            original_data_url,
            compressed_data_url,
        })
    })
    .await
    .map_err(|e| format!("Preview task failed: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_nested_dirs_and_skip_hidden_dirs() {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("photos");
        let l1 = root.join("a");
        let l2 = l1.join("b");
        let l3 = l2.join("c");
        let hidden = root.join(".git").join("objects");
        let nm = root.join("node_modules").join("pkg");

        fs::create_dir_all(&l3).unwrap();
        fs::create_dir_all(&hidden).unwrap();
        fs::create_dir_all(&nm).unwrap();

        fs::write(root.join("top.jpg"), b"x").unwrap();
        fs::write(l1.join("one.png"), b"x").unwrap();
        fs::write(l2.join("two.webp"), b"x").unwrap();
        fs::write(l3.join("three.JPG"), b"x").unwrap();
        fs::write(l3.join("readme.txt"), b"x").unwrap();
        fs::write(hidden.join("skip.jpg"), b"x").unwrap();
        fs::write(nm.join("skip.png"), b"x").unwrap();

        let found = scan_paths_sync(vec![root.to_string_lossy().to_string()]);
        let mut names: Vec<String> = found.into_iter().map(|f| f.name).collect();
        names.sort();
        assert_eq!(names, vec!["one.png", "three.JPG", "top.jpg", "two.webp"]);
    }

    #[test]
    fn app_settings_deserializes_legacy_json_with_defaults() {
        let legacy = r#"{"theme":"dark","suffix":"-min","threads":4,"preserveExif":true}"#;
        let parsed: AppSettings = serde_json::from_str(legacy).unwrap();
        assert_eq!(parsed.lang, "en");
        assert_eq!(parsed.theme, "dark");
        assert_eq!(parsed.suffix, "-min");
        assert_eq!(parsed.threads, 4);
        assert!(parsed.preserve_exif);
        assert!(parsed.preserve_icc);
        assert!(parsed.auto_check_update);
        assert!(!parsed.auto_download_update);
        assert_eq!(parsed.skipped_version, None);
        assert_eq!(parsed.compress_settings, None);

        assert_eq!(AppSettings::default().lang, "en");
        assert!(AppSettings::default().preserve_icc);
        assert_eq!(AppSettings::default().suffix, "-zippix");
        assert!(AppSettings::default().auto_check_update);
    }

    #[test]
    fn app_settings_roundtrips_compress_settings() {
        let settings = AppSettings {
            lang: "zh-CN".to_string(),
            compress_settings: Some(SavedCompressSettings {
                width: "1920".to_string(),
                height: "".to_string(),
                keep_aspect_ratio: true,
                resize_mode: "crop".to_string(),
                compression_kind: "targetSize".to_string(),
                strength: 4,
                target_size_value: 300,
                target_size_unit: "KB".to_string(),
                target_format: "webp".to_string(),
                save_mode: "customDir".to_string(),
                custom_dir: "/tmp/out".to_string(),
                web_save_mode: "download".to_string(),
            }),
            ..Default::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let back: AppSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.lang, "zh-CN");
        assert_eq!(back.compress_settings, settings.compress_settings);
    }

    #[test]
    fn open_paths_buffers_until_frontend_ready() {
        let state = AppState::new();
        assert!(!state.push_open_paths(vec!["/tmp/a.png".into()]));
        assert!(!state.push_open_paths(vec!["/tmp/b.jpg".into()]));
        let drained = state.take_open_paths_and_mark_ready();
        assert_eq!(drained, vec!["/tmp/a.png", "/tmp/b.jpg"]);
        assert!(state.take_open_paths_and_mark_ready().is_empty());
        assert!(state.push_open_paths(vec!["/tmp/c.webp".into()]));
    }
}
