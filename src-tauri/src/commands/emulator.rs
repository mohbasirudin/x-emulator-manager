//! Tauri commands exposed to the frontend.

use tauri::State;

use crate::models::emulator::{AndroidSdkInfo, AppError, EmulatorInfo};
use crate::services::android_sdk;
use crate::services::emulator_service::EmulatorManager;
use crate::services::settings_store::SettingsStore;

#[tauri::command]
pub async fn detect_android_sdk(
    settings: State<'_, SettingsStore>,
) -> Result<AndroidSdkInfo, AppError> {
    android_sdk::resolve_active_sdk(&settings.get())
}

#[tauri::command]
pub async fn get_emulators(
    manager: State<'_, EmulatorManager>,
    settings: State<'_, SettingsStore>,
) -> Result<Vec<EmulatorInfo>, AppError> {
    let sdk = android_sdk::resolve_active_sdk(&settings.get())?;
    manager.get_emulators(&sdk).await
}

#[tauri::command]
pub async fn get_emulator_status(
    manager: State<'_, EmulatorManager>,
    settings: State<'_, SettingsStore>,
    name: String,
) -> Result<EmulatorInfo, AppError> {
    let sdk = android_sdk::resolve_active_sdk(&settings.get())?;
    manager.get_emulator_status(&sdk, &name).await
}

#[tauri::command]
pub async fn launch_emulator(
    manager: State<'_, EmulatorManager>,
    settings: State<'_, SettingsStore>,
    name: String,
) -> Result<EmulatorInfo, AppError> {
    let sdk = android_sdk::resolve_active_sdk(&settings.get())?;
    manager.launch_emulator(&sdk, &name).await
}

#[tauri::command]
pub async fn stop_emulator(
    manager: State<'_, EmulatorManager>,
    settings: State<'_, SettingsStore>,
    name: String,
) -> Result<EmulatorInfo, AppError> {
    let sdk = android_sdk::resolve_active_sdk(&settings.get())?;
    manager.stop_emulator(&sdk, &name).await
}
