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
    compress_bytes_with_thumbnail, detect_format, platform_capabilities, AnimationKind,
    CompressOptions, DecodedImage, ImageFormat, ResizeMode, ResizeOptions, TargetFormat,
};

use crate::io::{
    detect_animation_from_file, is_same_file_or_path, normalize_path_key,
    remove_old_original_desktop, resolve_output_path, write_atomic, OutputPathAllocator,
};
use crate::thumb::{CachedThumbnail, ThumbStore, THUMBNAIL_MAX_DIM};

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

#[derive(Debug, Clone)]
pub struct BackupEntry {
    pub original_path: PathBuf,
    pub backup_path: PathBuf,
    pub current_output_path: Option<PathBuf>,
    pub overwritten: bool,
    pub restored: bool,
    pub has_attention: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub original_path: String,
    pub ok: bool,
    pub restored_path: Option<String>,
    pub removed_output_path: Option<String>,
    pub error: Option<String>,
}

pub struct AppState {
    pub active_batches: Mutex<HashMap<String, Arc<AtomicBool>>>,
    pub backup_dir: Mutex<Option<TempDir>>,
    pub backups: Mutex<HashMap<String, BackupEntry>>,
    pub backup_seq: AtomicUsize,
    pub non_overwrite_outputs: Mutex<HashMap<String, PathBuf>>,
    pub pending_open_paths: Mutex<Vec<String>>,
    pub frontend_ready: AtomicBool,
    pub close_confirmed: AtomicBool,
    pub thumbs: ThumbStore,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            active_batches: Mutex::new(HashMap::new()),
            backup_dir: Mutex::new(None),
            backups: Mutex::new(HashMap::new()),
            backup_seq: AtomicUsize::new(0),
            non_overwrite_outputs: Mutex::new(HashMap::new()),
            pending_open_paths: Mutex::new(Vec::new()),
            frontend_ready: AtomicBool::new(false),
            close_confirmed: AtomicBool::new(false),
            thumbs: ThumbStore::new(),
        }
    }

    pub fn get_existing_backup_path(&self, original_path: &Path) -> Option<PathBuf> {
        let key = normalize_path_key(original_path);
        self.backups
            .lock()
            .ok()
            .and_then(|b| b.get(&key).map(|e| e.backup_path.clone()))
            .filter(|p| p.exists())
    }

    pub fn ensure_backup(&self, original_path: &Path) -> Result<PathBuf, String> {
        let key = normalize_path_key(original_path);
        let mut backups = self.backups.lock().map_err(|e| e.to_string())?;
        if let Some(existing) = backups.get(&key) {
            if existing.backup_path.exists() {
                return Ok(existing.backup_path.clone());
            }
        }
        if !original_path.exists() {
            return Err("Original file no longer exists".to_string());
        }
        let mut dir_guard = self.backup_dir.lock().map_err(|e| e.to_string())?;
        if dir_guard.is_none() {
            *dir_guard =
                Some(TempDir::new().map_err(|e| format!("Failed to create backup dir: {e}"))?);
        }
        let dir = dir_guard.as_ref().unwrap().path();
        let file_name = format!(
            "bk_{}_{}",
            self.backup_seq.fetch_add(1, Ordering::Relaxed),
            original_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("img")
        );
        let dst = dir.join(file_name);
        fs::copy(original_path, &dst).map_err(|e| format!("Failed to back up original file: {e}"))?;
        backups.insert(
            key,
            BackupEntry {
                original_path: original_path.to_path_buf(),
                backup_path: dst.clone(),
                current_output_path: None,
                overwritten: false,
                restored: false,
                has_attention: false,
            },
        );
        Ok(dst)
    }

    pub fn unresolved_attention_backup_count(&self) -> usize {
        self.backups
            .lock()
            .ok()
            .map(|map| {
                map.values()
                    .filter(|e| e.overwritten && !e.restored && e.has_attention)
                    .count()
            })
            .unwrap_or(0)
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

    pub fn dismiss_backups(&self, paths: &[String]) {
        if paths.is_empty() {
            return;
        }
        let has_active_batch = self
            .active_batches
            .lock()
            .map(|m| !m.is_empty())
            .unwrap_or(true);
        let keys: Vec<String> = paths
            .iter()
            .map(|p| normalize_path_key(Path::new(p)))
            .collect();
        let mut removed_files = Vec::new();
        if let Ok(mut b) = self.backups.lock() {
            for key in &keys {
                if let Some(entry) = b.remove(key) {
                    removed_files.push(entry.backup_path);
                }
            }
        }
        if let Ok(mut n) = self.non_overwrite_outputs.lock() {
            for key in &keys {
                n.remove(key);
            }
        }
        if !has_active_batch {
            for path in removed_files {
                let _ = fs::remove_file(&path);
            }
        }
    }

    pub fn clear_backups(&self) {
        if let Ok(mut b) = self.backups.lock() {
            b.clear();
        }
        if let Ok(mut n) = self.non_overwrite_outputs.lock() {
            n.clear();
        }
        if let Ok(mut d) = self.backup_dir.lock() {
            d.take();
        }
        self.thumbs.clear();
    }
}

fn restore_entry_in_map(
    backups: &mut HashMap<String, BackupEntry>,
    original_path_str: &str,
) -> RestoreResult {
    let key = normalize_path_key(Path::new(original_path_str));
    let Some(entry) = backups.get_mut(&key) else {
        return RestoreResult {
            original_path: original_path_str.to_string(),
            ok: false,
            restored_path: None,
            removed_output_path: None,
            error: Some("No session backup available for this file".to_string()),
        };
    };

    if !entry.backup_path.exists() {
        return RestoreResult {
            original_path: original_path_str.to_string(),
            ok: false,
            restored_path: None,
            removed_output_path: None,
            error: Some("Session backup file is missing".to_string()),
        };
    }

    let bytes = match fs::read(&entry.backup_path) {
        Ok(b) => b,
        Err(e) => {
            return RestoreResult {
                original_path: original_path_str.to_string(),
                ok: false,
                restored_path: None,
                removed_output_path: None,
                error: Some(format!("Failed to read backup: {e}")),
            };
        }
    };

    if let Err(e) = write_atomic(&entry.original_path, &bytes, true) {
        return RestoreResult {
            original_path: original_path_str.to_string(),
            ok: false,
            restored_path: None,
            removed_output_path: None,
            error: Some(format!("Failed to restore original file: {e}")),
        };
    }

    let mut removed_output_path = None;
    if let Some(prev_out) = entry.current_output_path.take() {
        if !is_same_file_or_path(&prev_out, &entry.original_path)
            && entry.original_path.exists()
            && prev_out.exists()
            && fs::remove_file(&prev_out).is_ok()
        {
            removed_output_path = Some(prev_out.to_string_lossy().to_string());
        }
    }

    entry.overwritten = false;
    entry.restored = true;
    entry.has_attention = false;

    RestoreResult {
        original_path: original_path_str.to_string(),
        ok: true,
        restored_path: Some(entry.original_path.to_string_lossy().to_string()),
        removed_output_path,
        error: None,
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
    pub thumb_key: String,
    pub animation_kind: Option<AnimationKind>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchTaskInput {
    pub id: String,
    pub path: String,
    pub name: String,
    pub relative_path: Option<String>,
    #[serde(default)]
    pub target_format_override: Option<TargetFormat>,
    #[serde(default)]
    pub skip_resize: bool,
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
        #[serde(rename = "canRestore")]
        can_restore: bool,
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
            if seen.insert(normalize_path_key(&root)) {
                let size = fs::metadata(&root).map(|m| m.len()).unwrap_or(0);
                let name = root
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("image")
                    .to_string();
                let animation_kind = detect_animation_from_file(&root, format);
                out.push(ScannedFile {
                    path: root.to_string_lossy().to_string(),
                    name,
                    relative_path: None,
                    size,
                    format,
                    thumb_key: String::new(),
                    animation_kind,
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
                if !seen.insert(normalize_path_key(&p)) {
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
                let animation_kind = detect_animation_from_file(&p, format);
                out.push(ScannedFile {
                    path: p.to_string_lossy().to_string(),
                    name,
                    relative_path: rel,
                    size,
                    format,
                    thumb_key: String::new(),
                    animation_kind,
                });
            }
        }
    }

    out
}

#[tauri::command]
pub async fn scan_paths(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<Vec<ScannedFile>, String> {
    let mut files = tauri::async_runtime::spawn_blocking(move || scan_paths_sync(paths))
        .await
        .map_err(|e| format!("Directory scan task failed: {e}"))?;

    let mut registered_ids = Vec::with_capacity(files.len());
    for f in &mut files {
        let id = state.thumbs.register_path(Path::new(&f.path));
        f.thumb_key = id.to_string();
        registered_ids.push(id);
    }

    state.thumbs.prewarm_ids(registered_ids);

    Ok(files)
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
pub fn dismiss_session_backups(state: State<'_, AppState>, paths: Vec<String>) {
    state.dismiss_backups(&paths);
}

#[tauri::command]
pub async fn restore_originals(
    app: AppHandle,
    paths: Vec<String>,
) -> Result<Vec<RestoreResult>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut backups = state.backups.lock().map_err(|e| e.to_string())?;
        let results: Vec<RestoreResult> = paths
            .iter()
            .map(|p| restore_entry_in_map(&mut backups, p))
            .collect();
        Ok(results)
    })
    .await
    .map_err(|e| format!("Restore task failed: {e}"))?
}

#[tauri::command]
pub fn confirm_close_app(app: AppHandle, state: State<'_, AppState>) {
    state.close_confirmed.store(true, Ordering::SeqCst);
    state.clear_backups();
    app.exit(0);
}

#[tauri::command]
pub async fn compress_batch(
    app: AppHandle,
    batch_id: String,
    tasks: Vec<BatchTaskInput>,
    options: CompressOptions,
    output_config: DesktopOutputConfig,
    threads: usize,
    on_event: Channel<BatchEvent>,
) -> Result<(), String> {
    let state = app.state::<AppState>();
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

    let is_overwrite = output_config.mode == "overwrite";

    // Prepare source paths & mandatory backups before parallel processing.
    // Always prefer an existing in-session backup (even if the original was moved to Trash
    // by a prior cross-format overwrite, or if the user switched back to non-overwrite mode).
    let mut prepared_sources: Vec<(BatchTaskInput, Result<PathBuf, String>)> =
        Vec::with_capacity(tasks.len());
    let mut batch_source_keys: HashSet<String> = HashSet::with_capacity(tasks.len());
    for task in tasks {
        let orig = PathBuf::from(&task.path);
        batch_source_keys.insert(normalize_path_key(&orig));
        let read_result = if let Some(existing_bk) = state.get_existing_backup_path(&orig) {
            Ok(existing_bk)
        } else if is_overwrite {
            state
                .ensure_backup(&orig)
                .map_err(|e| format!("Failed to back up original before overwrite: {e}"))
        } else {
            Ok(orig)
        };
        prepared_sources.push((task, read_result));
    }

    let known_task_outputs: HashMap<String, String> = if is_overwrite {
        state
            .backups
            .lock()
            .ok()
            .map(|b| {
                b.iter()
                    .filter_map(|(k, e)| {
                        e.current_output_path
                            .as_ref()
                            .map(|p| (k.clone(), normalize_path_key(p)))
                    })
                    .collect()
            })
            .unwrap_or_default()
    } else {
        state
            .non_overwrite_outputs
            .lock()
            .ok()
            .map(|m| {
                m.iter()
                    .map(|(k, p)| (k.clone(), normalize_path_key(p)))
                    .collect()
            })
            .unwrap_or_default()
    };
    let allocator = Arc::new(OutputPathAllocator::new(
        batch_source_keys,
        known_task_outputs,
    ));

    let batch_id_clone = batch_id.clone();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(num_threads)
        .build()
        .map_err(|e| format!("Failed to initialize thread pool: {e}"))?;

    let durable_write = is_overwrite;
    let thumbs = state.thumbs.clone();
    let app_for_worker = app.clone();
    let join_handle = tauri::async_runtime::spawn_blocking(move || {
        let app_state = app_for_worker.state::<AppState>();
        let next_idx = AtomicUsize::new(0);
        let worker_count = num_threads.min(prepared_sources.len().max(1));
        pool.install(|| {
            (0..worker_count).into_par_iter().for_each(|_| loop {
                let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                if idx >= prepared_sources.len() {
                    break;
                }
                let (task, read_result) = &prepared_sources[idx];
                if cancel_flag.load(Ordering::Relaxed) {
                    let _ = on_event.send(BatchEvent::Cancelled {
                        id: task.id.clone(),
                    });
                    continue;
                }
                let _ = on_event.send(BatchEvent::Started {
                    id: task.id.clone(),
                });
                let read_path = match read_result {
                    Ok(p) => p,
                    Err(err_msg) => {
                        let _ = on_event.send(BatchEvent::Failed {
                            id: task.id.clone(),
                            error: err_msg.clone(),
                        });
                        continue;
                    }
                };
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

                let mut task_opts = options.clone();
                if let Some(fmt_override) = task.target_format_override {
                    task_opts.target_format = fmt_override;
                }
                if task.skip_resize {
                    task_opts.resize = ResizeOptions::default();
                }

                let orig_path = Path::new(&task.path);
                let orig_key = normalize_path_key(orig_path);
                let thumb_id = thumbs.lookup_id(orig_path);
                let need_thumb = thumb_id.is_some_and(|id| !thumbs.has_cached(id));
                let thumb_dim = need_thumb.then_some(THUMBNAIL_MAX_DIM);
                match compress_bytes_with_thumbnail(&data, Some(&task.name), &task_opts, thumb_dim) {
                    Ok((mut outcome, thumb)) => {
                        if let (Some(id), Some(tb)) = (thumb_id, thumb) {
                            thumbs.put_cached(
                                id,
                                Some(CachedThumbnail {
                                    bytes: tb.bytes,
                                    mime: tb.mime,
                                }),
                            );
                        }
                        let custom_dir_path = output_config.custom_dir.as_deref().map(Path::new);
                        let candidate = resolve_output_path(
                            orig_path,
                            task.relative_path.as_deref(),
                            outcome.output_format,
                            &output_config.mode,
                            custom_dir_path,
                            &output_config.suffix,
                        );
                        let (out_path, renamed_collision) =
                            allocator.allocate(orig_path, candidate, is_overwrite);
                        let output_name = out_path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("output")
                            .to_string();
                        if renamed_collision {
                            append_note(
                                &mut outcome.note,
                                format!("Saved as {output_name} to avoid overwriting existing file"),
                            );
                        }

                        let (was_previously_overwritten, prev_output_path) = app_state
                            .backups
                            .lock()
                            .ok()
                            .and_then(|b| {
                                b.get(&orig_key)
                                    .map(|e| (e.overwritten, e.current_output_path.clone()))
                            })
                            .unwrap_or((false, None));

                        let same_as_orig = is_same_file_or_path(&out_path, orig_path);
                        let skip_disk_write = is_overwrite
                            && outcome.skipped_no_savings
                            && same_as_orig
                            && !was_previously_overwritten
                            && orig_path.exists();

                        if !skip_disk_write {
                            if let Err(e) = write_atomic(&out_path, &outcome.bytes, durable_write) {
                                let _ = on_event.send(BatchEvent::Failed {
                                    id: task.id.clone(),
                                    error: format!("Failed to write output file: {e}"),
                                });
                                continue;
                            }
                        }

                        let can_restore = if is_overwrite {
                            if !skip_disk_write {
                                if let Some(prev) = prev_output_path {
                                    if !is_same_file_or_path(&prev, &out_path)
                                        && !is_same_file_or_path(&prev, orig_path)
                                        && prev.exists()
                                    {
                                        let _ = fs::remove_file(&prev);
                                    }
                                }
                                if !same_as_orig && orig_path.exists() {
                                    remove_old_original_desktop(orig_path, &out_path);
                                }
                            }
                            let is_pristine = skip_disk_write
                                || (outcome.skipped_no_savings && same_as_orig);
                            if let Ok(mut b) = app_state.backups.lock() {
                                if let Some(entry) = b.get_mut(&orig_key) {
                                    if is_pristine {
                                        entry.overwritten = false;
                                        entry.restored = false;
                                        entry.current_output_path = None;
                                        entry.has_attention = false;
                                    } else {
                                        entry.overwritten = true;
                                        entry.restored = false;
                                        entry.current_output_path = Some(out_path.clone());
                                        entry.has_attention = outcome.note.is_some();
                                    }
                                }
                            }
                            !is_pristine
                        } else {
                            if let Ok(mut n) = app_state.non_overwrite_outputs.lock() {
                                n.insert(orig_key.clone(), out_path.clone());
                            }
                            app_state
                                .backups
                                .lock()
                                .ok()
                                .and_then(|b| b.get(&orig_key).map(|e| e.overwritten && !e.restored))
                                .unwrap_or(false)
                        };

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
                            can_restore,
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

#[tauri::command]
pub async fn read_preview_data(
    state: State<'_, AppState>,
    original_path: String,
    output_path: String,
) -> Result<PreviewResponse, String> {
    let orig = PathBuf::from(&original_path);
    let actual_orig = state
        .get_existing_backup_path(&orig)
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

    #[test]
    fn backup_persists_after_original_removed_and_restores_losslessly() {
        let dir = TempDir::new().unwrap();
        let orig = dir.path().join("anim.gif");
        let converted = dir.path().join("anim.jpg");
        let original_bytes = b"GIF89a-original-bytes".to_vec();
        fs::write(&orig, &original_bytes).unwrap();

        let state = AppState::new();
        let bk = state.ensure_backup(&orig).unwrap();
        assert!(bk.exists());

        // Simulate cross-format overwrite: write converted jpg & remove original gif
        fs::write(&converted, b"fake-jpeg").unwrap();
        fs::remove_file(&orig).unwrap();

        // Lookup must succeed even when orig.exists() == false
        assert_eq!(state.get_existing_backup_path(&orig), Some(bk.clone()));

        // Mark overwritten with attention notice
        let key = normalize_path_key(&orig);
        {
            let mut map = state.backups.lock().unwrap();
            let entry = map.get_mut(&key).unwrap();
            entry.overwritten = true;
            entry.current_output_path = Some(converted.clone());
            entry.has_attention = true;
        }
        assert_eq!(state.unresolved_attention_backup_count(), 1);

        // Restore must write exact original bytes back, remove converted jpg, and keep backup
        let res = {
            let mut map = state.backups.lock().unwrap();
            restore_entry_in_map(&mut map, &orig.to_string_lossy())
        };
        assert!(res.ok);
        assert_eq!(fs::read(&orig).unwrap(), original_bytes);
        assert!(!converted.exists(), "converted output should be removed on restore");
        assert!(bk.exists(), "session backup must stay available for future recompress");
        assert_eq!(state.unresolved_attention_backup_count(), 0);
    }

    #[test]
    fn dismiss_session_backups_clears_attention_and_avoids_filename_collision() {
        let dir = TempDir::new().unwrap();
        let d1 = dir.path().join("dir1");
        let d2 = dir.path().join("dir2");
        fs::create_dir_all(&d1).unwrap();
        fs::create_dir_all(&d2).unwrap();
        let p1 = d1.join("photo.png");
        let p2 = d2.join("photo.png");
        fs::write(&p1, b"photo-one").unwrap();
        fs::write(&p2, b"photo-two").unwrap();

        let state = AppState::new();
        let bk1 = state.ensure_backup(&p1).unwrap();
        {
            let mut map = state.backups.lock().unwrap();
            let key1 = normalize_path_key(&p1);
            let entry = map.get_mut(&key1).unwrap();
            entry.overwritten = true;
            entry.has_attention = true;
        }
        assert_eq!(state.unresolved_attention_backup_count(), 1);

        let bk2 = state.ensure_backup(&p2).unwrap();
        assert_ne!(bk1, bk2);

        state.dismiss_backups(&[p1.to_string_lossy().to_string()]);
        assert_eq!(state.unresolved_attention_backup_count(), 0);
        assert!(state.get_existing_backup_path(&p1).is_none());
        assert!(!bk1.exists(), "dismissed backup file should be deleted when idle");
        assert!(bk2.exists(), "unrelated backup must remain intact");

        // Re-backing up p1 must use monotonic backup_seq and never collide with bk2
        let bk1_new = state.ensure_backup(&p1).unwrap();
        assert_ne!(bk1_new, bk2);
        assert!(bk1_new.exists());
        assert!(bk2.exists());
        assert_eq!(fs::read(&bk1_new).unwrap(), b"photo-one");
        assert_eq!(fs::read(&bk2).unwrap(), b"photo-two");
    }
}
