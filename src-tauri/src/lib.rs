mod commands;
mod io;

use tauri::Manager;

pub fn run() {
    let state = commands::AppState::new();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            #[cfg(desktop)]
            app.handle()
                .plugin(tauri_plugin_updater::Builder::new().build())?;
            Ok(())
        })
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::get_capabilities,
            commands::load_settings,
            commands::save_settings,
            commands::scan_paths,
            commands::compress_batch,
            commands::cancel_batch,
            commands::clear_session_backups,
            commands::reveal_in_folder,
            commands::read_thumbnail,
            commands::read_preview_data,
        ])
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                if let Some(state) = window.try_state::<commands::AppState>() {
                    state.clear_backups();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Zippix");
}
