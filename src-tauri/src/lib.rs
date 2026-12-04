mod commands;
mod models;
mod services;

use services::emulator_service::EmulatorManager;
use services::settings_store::SettingsStore;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(EmulatorManager::default())
        .setup(|app| {
            let settings_file = app
                .path()
                .app_config_dir()
                .ok()
                .map(|directory| directory.join("settings.json"));
            app.manage(SettingsStore::load(settings_file));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::emulator::detect_android_sdk,
            commands::emulator::get_emulators,
            commands::emulator::get_emulator_status,
            commands::emulator::launch_emulator,
            commands::emulator::stop_emulator,
            commands::sdk::get_sdk_paths,
            commands::sdk::add_sdk_path,
            commands::sdk::remove_sdk_path,
            commands::sdk::set_active_sdk_path,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
