mod commands;
mod config;
mod error;
mod language;
mod output;
mod scan;
mod state;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(state::AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::add_files,
            commands::add_folder,
            commands::remove_path,
            commands::clear_all,
            commands::cancel_operation,
            commands::copy_combined,
            commands::preview_combined,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}