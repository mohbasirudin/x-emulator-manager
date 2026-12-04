//! Persists the user's SDK folders in `settings.json` inside the app config directory.

use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use crate::models::emulator::{AppError, SdkSettings};

pub struct SettingsStore {
    /// `None` when the config directory could not be resolved; settings then live in memory only.
    file_path: Option<PathBuf>,
    settings: Mutex<SdkSettings>,
}

impl SettingsStore {
    /// Loads settings from disk, falling back to defaults if the file is missing or unreadable.
    pub fn load(file_path: Option<PathBuf>) -> Self {
        let settings = file_path
            .as_ref()
            .and_then(|path| fs::read_to_string(path).ok())
            // Editors such as Notepad may save a UTF-8 byte order mark, which serde_json rejects.
            .and_then(|json| serde_json::from_str(json.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default();
        Self {
            file_path,
            settings: Mutex::new(settings),
        }
    }

    pub fn get(&self) -> SdkSettings {
        self.lock().clone()
    }

    /// Applies `change` and saves the result. Nothing changes if `change` or the save fails.
    pub fn update(
        &self,
        change: impl FnOnce(&mut SdkSettings) -> Result<(), AppError>,
    ) -> Result<SdkSettings, AppError> {
        let mut current = self.lock();
        let mut updated = current.clone();
        change(&mut updated)?;
        self.save(&updated)?;
        *current = updated.clone();
        Ok(updated)
    }

    fn save(&self, settings: &SdkSettings) -> Result<(), AppError> {
        let Some(path) = &self.file_path else {
            return Ok(());
        };
        let json = serde_json::to_string_pretty(settings)
            .map_err(|error| AppError::SettingsFailed(error.to_string()))?;
        if let Some(directory) = path.parent() {
            fs::create_dir_all(directory)
                .map_err(|error| AppError::SettingsFailed(error.to_string()))?;
        }
        // Write to a temporary file first so a crash never leaves a half-written settings file.
        let temporary = path.with_extension("json.tmp");
        fs::write(&temporary, json)
            .and_then(|()| fs::rename(&temporary, path))
            .map_err(|error| AppError::SettingsFailed(error.to_string()))
    }

    fn lock(&self) -> MutexGuard<'_, SdkSettings> {
        self.settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_reloads_settings() {
        let path = std::env::temp_dir()
            .join("aem-test-settings")
            .join("settings.json");
        let _ = fs::remove_file(&path);

        let store = SettingsStore::load(Some(path.clone()));
        store
            .update(|settings| {
                settings.custom_sdk_paths.push(PathBuf::from(r"D:\Sdk"));
                settings.active_sdk_path = Some(PathBuf::from(r"D:\Sdk"));
                Ok(())
            })
            .unwrap();

        let reloaded = SettingsStore::load(Some(path.clone())).get();
        assert_eq!(reloaded.custom_sdk_paths, vec![PathBuf::from(r"D:\Sdk")]);
        assert_eq!(reloaded.active_sdk_path, Some(PathBuf::from(r"D:\Sdk")));
        fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn loads_settings_with_byte_order_mark() {
        let path = std::env::temp_dir().join("aem-test-settings-bom.json");
        fs::write(&path, "\u{feff}{\"customSdkPaths\":[\"D:\\\\Sdk\"],\"activeSdkPath\":null}").unwrap();
        let settings = SettingsStore::load(Some(path.clone())).get();
        assert_eq!(settings.custom_sdk_paths, vec![PathBuf::from(r"D:\Sdk")]);
        fs::remove_file(path).ok();
    }

    #[test]
    fn failed_change_keeps_previous_settings() {
        let store = SettingsStore::load(None);
        let result = store.update(|settings| {
            settings.custom_sdk_paths.push(PathBuf::from("X"));
            Err(AppError::InvalidSdkPath("bad".into()))
        });
        assert!(result.is_err());
        assert!(store.get().custom_sdk_paths.is_empty());
    }
}
