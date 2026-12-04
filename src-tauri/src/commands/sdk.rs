//! Tauri commands for choosing which Android SDK the app uses.

use std::path::PathBuf;

use tauri::State;

use crate::models::emulator::{AppError, SdkPathEntry, SdkPathsOverview, SdkSettings};
use crate::services::android_sdk::{self, same_path};
use crate::services::settings_store::SettingsStore;

#[tauri::command]
pub async fn get_sdk_paths(
    settings: State<'_, SettingsStore>,
) -> Result<SdkPathsOverview, AppError> {
    Ok(overview(&settings.get()))
}

/// Adds an SDK folder and makes it the active SDK. Invalid folders are rejected.
#[tauri::command]
pub async fn add_sdk_path(
    settings: State<'_, SettingsStore>,
    path: String,
) -> Result<SdkPathsOverview, AppError> {
    let requested = PathBuf::from(path.trim().trim_matches('"'));
    if requested.as_os_str().is_empty() {
        return Err(AppError::InvalidSdkPath(
            "Choose an SDK folder.".to_string(),
        ));
    }
    let sdk = android_sdk::sdk_at(&requested)?;
    let root = sdk.sdk_root.unwrap_or(requested);

    let updated = settings.update(|settings| {
        let existing = settings
            .custom_sdk_paths
            .iter()
            .find(|known| same_path(known, &root))
            .cloned();
        let root = existing.unwrap_or_else(|| {
            settings.custom_sdk_paths.push(root.clone());
            root
        });
        settings.active_sdk_path = Some(root);
        Ok(())
    })?;
    Ok(overview(&updated))
}

/// Removes an SDK folder. If it was active, the app falls back to auto-detection.
#[tauri::command]
pub async fn remove_sdk_path(
    settings: State<'_, SettingsStore>,
    path: String,
) -> Result<SdkPathsOverview, AppError> {
    let target = PathBuf::from(path);
    let updated = settings.update(|settings| {
        settings
            .custom_sdk_paths
            .retain(|known| !same_path(known, &target));
        if settings
            .active_sdk_path
            .as_ref()
            .is_some_and(|active| same_path(active, &target))
        {
            settings.active_sdk_path = None;
        }
        Ok(())
    })?;
    Ok(overview(&updated))
}

/// Selects the SDK to use. `None` switches back to automatic detection.
#[tauri::command]
pub async fn set_active_sdk_path(
    settings: State<'_, SettingsStore>,
    path: Option<String>,
) -> Result<SdkPathsOverview, AppError> {
    let updated = settings.update(|settings| {
        settings.active_sdk_path = match path {
            None => None,
            Some(path) => {
                let target = PathBuf::from(path);
                let known = settings
                    .custom_sdk_paths
                    .iter()
                    .find(|known| same_path(known, &target))
                    .cloned()
                    .ok_or_else(|| {
                        AppError::InvalidSdkPath(format!(
                            "{} is not in the SDK list.",
                            target.display()
                        ))
                    })?;
                android_sdk::sdk_at(&known)?;
                Some(known)
            }
        };
        Ok(())
    })?;
    Ok(overview(&updated))
}

fn overview(settings: &SdkSettings) -> SdkPathsOverview {
    let (auto_detected, auto_detect_error) = match android_sdk::detect_android_sdk() {
        Ok(sdk) => (Some(sdk), None),
        Err(error) => (None, Some(error.to_string())),
    };
    let custom_paths = settings
        .custom_sdk_paths
        .iter()
        .map(|path| match android_sdk::sdk_at(path) {
            Ok(_) => SdkPathEntry {
                path: path.clone(),
                is_valid: true,
                error_message: None,
            },
            Err(error) => SdkPathEntry {
                path: path.clone(),
                is_valid: false,
                error_message: Some(error.to_string()),
            },
        })
        .collect();
    SdkPathsOverview {
        auto_detected,
        auto_detect_error,
        custom_paths,
        active_sdk_path: settings.active_sdk_path.clone(),
    }
}
