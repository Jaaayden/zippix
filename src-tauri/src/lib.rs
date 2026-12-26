mod commands;
mod io;
mod thumb;

use std::path::Path;
use std::sync::atomic::Ordering;

use tauri::{Emitter, Manager};

pub fn run() {
    let state = commands::AppState::new();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            #[cfg(desktop)]
            app.handle()
                .plugin(tauri_plugin_updater::Builder::new().build())?;

            let cli_paths: Vec<String> = std::env::args()
                .skip(1)
                .filter(|arg| !arg.starts_with('-') && Path::new(arg).exists())
                .collect();
            if !cli_paths.is_empty() {
                app.state::<commands::AppState>().push_open_paths(cli_paths);
            }
            Ok(())
        })
        .manage(state)
        .register_asynchronous_uri_scheme_protocol("zippixthumb", |ctx, request, responder| {
            ctx.app_handle()
                .state::<commands::AppState>()
                .thumbs
                .handle_protocol_request(request, responder);
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_capabilities,
            commands::load_settings,
            commands::save_settings,
            commands::scan_paths,
            commands::compress_batch,
            commands::cancel_batch,
            commands::clear_session_backups,
            commands::dismiss_session_backups,
            commands::restore_originals,
            commands::confirm_close_app,
            commands::reveal_in_folder,
            commands::read_preview_data,
            commands::take_pending_open_paths,
        ])
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                if let Some(state) = window.try_state::<commands::AppState>() {
                    if !state.close_confirmed.load(Ordering::SeqCst) {
                        let count = state.unresolved_attention_backup_count();
                        if count > 0 {
                            api.prevent_close();
                            let _ = window.emit("zippix://close-requested-with-attention", count);
                        }
                    }
                }
            }
            tauri::WindowEvent::Destroyed => {
                if let Some(state) = window.try_state::<commands::AppState>() {
                    state.clear_backups();
                }
            }
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("error while building Zippix");

    app.run(|app_handle, event| match event {
        tauri::RunEvent::ExitRequested { api, .. } => {
            let state = app_handle.state::<commands::AppState>();
            if !state.close_confirmed.load(Ordering::SeqCst) {
                let count = state.unresolved_attention_backup_count();
                if count > 0 {
                    api.prevent_exit();
                    if let Some(win) = app_handle.get_webview_window("main") {
                        let _ = win.unminimize();
                        let _ = win.set_focus();
                    }
                    let _ = app_handle.emit("zippix://close-requested-with-attention", count);
                }
            }
        }
        tauri::RunEvent::Exit => {
            app_handle.state::<commands::AppState>().clear_backups();
        }
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        tauri::RunEvent::Opened { urls } => {
            let paths: Vec<String> = urls
                .into_iter()
                .filter_map(|u| u.to_file_path().ok())
                .map(|p| p.to_string_lossy().to_string())
                .collect();
            if !paths.is_empty() {
                let ready = app_handle
                    .state::<commands::AppState>()
                    .push_open_paths(paths.clone());
                if ready {
                    let _ = app_handle.emit("zippix://open-paths", &paths);
                }
                if let Some(win) = app_handle.get_webview_window("main") {
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                }
            }
        }
        _ => {}
    });
}
