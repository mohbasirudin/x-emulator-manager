//! Locates the Android SDK and the `emulator` / `adb` executables.
//!
//! Detection priority:
//! 1. `ANDROID_HOME`
//! 2. `ANDROID_SDK_ROOT`
//! 3. Default SDK directory (`%LOCALAPPDATA%\Android\Sdk` on Windows)
//! 4. Executables available through `PATH`

use std::env;
use std::path::{Path, PathBuf};

use crate::models::emulator::{AndroidSdkInfo, AppError, SdkSettings};

#[cfg(windows)]
const EMULATOR_EXECUTABLE: &str = "emulator.exe";
#[cfg(not(windows))]
const EMULATOR_EXECUTABLE: &str = "emulator";

#[cfg(windows)]
const ADB_EXECUTABLE: &str = "adb.exe";
#[cfg(not(windows))]
const ADB_EXECUTABLE: &str = "adb";

/// Returns the SDK chosen in settings, or the automatically detected one.
pub fn resolve_active_sdk(settings: &SdkSettings) -> Result<AndroidSdkInfo, AppError> {
    match &settings.active_sdk_path {
        Some(root) => sdk_at(root),
        None => detect_android_sdk(),
    }
}

/// Validates a user-selected SDK folder. Selecting the `emulator` or `platform-tools`
/// subfolder by mistake is accepted and resolved to the SDK root.
pub fn sdk_at(root: &Path) -> Result<AndroidSdkInfo, AppError> {
    let candidates = [Some(root), root.parent()];
    for candidate in candidates.into_iter().flatten() {
        let emulator_path = emulator_path_in(candidate);
        let adb_path = adb_path_in(candidate);
        if emulator_path.is_file() && adb_path.is_file() {
            return Ok(AndroidSdkInfo {
                sdk_root: Some(candidate.to_path_buf()),
                emulator_path,
                adb_path,
                source: "custom".to_string(),
            });
        }
    }

    let display = root.display();
    let message = if !root.is_dir() {
        format!("SDK folder not found: {display}")
    } else if !emulator_path_in(root).is_file() && !adb_path_in(root).is_file() {
        format!("{display} is not an Android SDK folder (missing emulator and platform-tools).")
    } else if !emulator_path_in(root).is_file() {
        format!("{display} has no Android Emulator. Install it from the SDK Manager.")
    } else {
        format!("{display} has no Platform-Tools (adb). Install them from the SDK Manager.")
    };
    Err(AppError::InvalidSdkPath(message))
}

/// Compares paths the way Windows does: case-insensitive, ignoring trailing separators.
pub fn same_path(a: &Path, b: &Path) -> bool {
    let normalize = |path: &Path| {
        path.to_string_lossy()
            .trim_end_matches(['\\', '/'])
            .replace('/', "\\")
            .to_lowercase()
    };
    normalize(a) == normalize(b)
}

/// Detects the Android SDK, validating that both required executables exist.
pub fn detect_android_sdk() -> Result<AndroidSdkInfo, AppError> {
    let roots = candidate_sdk_roots();

    // Prefer the first SDK root that contains both tools.
    for (source, root) in &roots {
        let emulator_path = emulator_path_in(root);
        let adb_path = adb_path_in(root);
        if emulator_path.is_file() && adb_path.is_file() {
            return Ok(AndroidSdkInfo {
                sdk_root: Some(root.clone()),
                emulator_path,
                adb_path,
                source: source.to_string(),
            });
        }
    }

    // Otherwise take what an existing SDK root offers and fill the gaps from PATH.
    let sdk_root = roots.iter().find(|(_, root)| root.is_dir());
    let emulator_path = sdk_root
        .map(|(_, root)| emulator_path_in(root))
        .filter(|path| path.is_file())
        .or_else(|| find_in_path(EMULATOR_EXECUTABLE));
    let adb_path = sdk_root
        .map(|(_, root)| adb_path_in(root))
        .filter(|path| path.is_file())
        .or_else(|| find_in_path(ADB_EXECUTABLE));

    match (emulator_path, adb_path) {
        (Some(emulator_path), Some(adb_path)) => Ok(AndroidSdkInfo {
            sdk_root: sdk_root.map(|(_, root)| root.clone()),
            emulator_path,
            adb_path,
            source: sdk_root.map_or("PATH", |(source, _)| source).to_string(),
        }),
        (None, None) => Err(AppError::SdkNotFound),
        (None, Some(_)) => Err(AppError::EmulatorExecutableNotFound),
        (Some(_), None) => Err(AppError::AdbExecutableNotFound),
    }
}

fn candidate_sdk_roots() -> Vec<(&'static str, PathBuf)> {
    let mut roots = Vec::new();
    for variable in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(value) = non_empty_env(variable) {
            roots.push((variable, PathBuf::from(value)));
        }
    }
    if let Some(default_root) = default_sdk_root() {
        roots.push(("default", default_root));
    }
    roots
}

#[cfg(windows)]
fn default_sdk_root() -> Option<PathBuf> {
    non_empty_env("LOCALAPPDATA").map(|local| PathBuf::from(local).join("Android").join("Sdk"))
}

#[cfg(target_os = "macos")]
fn default_sdk_root() -> Option<PathBuf> {
    non_empty_env("HOME").map(|home| PathBuf::from(home).join("Library/Android/sdk"))
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn default_sdk_root() -> Option<PathBuf> {
    non_empty_env("HOME").map(|home| PathBuf::from(home).join("Android/Sdk"))
}

fn emulator_path_in(root: &Path) -> PathBuf {
    root.join("emulator").join(EMULATOR_EXECUTABLE)
}

fn adb_path_in(root: &Path) -> PathBuf {
    root.join("platform-tools").join(ADB_EXECUTABLE)
}

fn find_in_path(executable: &str) -> Option<PathBuf> {
    let path_variable = env::var_os("PATH")?;
    env::split_paths(&path_variable)
        .map(|directory| directory.join(executable))
        .find(|candidate| candidate.is_file())
}

fn non_empty_env(variable: &str) -> Option<String> {
    env::var(variable)
        .ok()
        .map(|value| value.trim().trim_matches('"').to_string())
        .filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_paths_case_insensitively() {
        assert!(same_path(
            Path::new(r"C:\Android\Sdk\"),
            Path::new("c:/android/sdk")
        ));
        assert!(!same_path(
            Path::new(r"C:\Android\Sdk"),
            Path::new(r"C:\Android\Sdk2")
        ));
    }

    #[test]
    fn rejects_folder_without_tools() {
        let error = sdk_at(&env::temp_dir()).unwrap_err();
        assert!(matches!(error, AppError::InvalidSdkPath(_)));
    }

    /// Run with no SDK reachable, e.g. `ANDROID_HOME= ANDROID_SDK_ROOT= LOCALAPPDATA=C:\nowhere PATH=`.
    #[test]
    #[ignore]
    fn reports_missing_sdk() {
        assert_eq!(detect_android_sdk().unwrap_err(), AppError::SdkNotFound);
    }
}
