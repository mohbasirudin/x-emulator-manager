use std::fmt;
use std::path::PathBuf;

use serde::{Deserialize, Serialize, Serializer};

/// Lifecycle status of a single Android Virtual Device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EmulatorStatus {
    Stopped,
    Starting,
    Running,
    Stopping,
    Error,
}

/// One AVD as shown in the frontend list.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmulatorInfo {
    pub name: String,
    pub status: EmulatorStatus,
    /// ADB serial (e.g. `emulator-5554`) when the emulator is attached to ADB.
    pub serial: Option<String>,
    /// User-facing explanation when `status` is `Error`.
    pub error_message: Option<String>,
}

/// Resolved Android SDK tool locations.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidSdkInfo {
    /// SDK root directory, when the tools were found inside one.
    pub sdk_root: Option<PathBuf>,
    pub emulator_path: PathBuf,
    pub adb_path: PathBuf,
    /// Where the SDK was found: `ANDROID_HOME`, `ANDROID_SDK_ROOT`, `default`, `PATH`
    /// or `custom` (a folder added by the user).
    pub source: String,
}

/// SDK folders the user added, persisted in `settings.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SdkSettings {
    pub custom_sdk_paths: Vec<PathBuf>,
    /// The SDK used for all operations; `None` means auto-detect.
    pub active_sdk_path: Option<PathBuf>,
}

/// A user-added SDK folder and whether it currently contains the required tools.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SdkPathEntry {
    pub path: PathBuf,
    pub is_valid: bool,
    pub error_message: Option<String>,
}

/// Everything the SDK settings panel shows.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SdkPathsOverview {
    /// Result of automatic detection, or `None` when no SDK was found automatically.
    pub auto_detected: Option<AndroidSdkInfo>,
    pub auto_detect_error: Option<String>,
    pub custom_paths: Vec<SdkPathEntry>,
    pub active_sdk_path: Option<PathBuf>,
}

/// An emulator instance currently attached to ADB.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningEmulator {
    pub serial: String,
    pub avd_name: Option<String>,
    /// `true` once `sys.boot_completed` reports `1`.
    pub boot_completed: bool,
}

/// Errors returned to the frontend. Serialized as a plain, user-friendly message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    SdkNotFound,
    EmulatorExecutableNotFound,
    AdbExecutableNotFound,
    InvalidSdkPath(String),
    SettingsFailed(String),
    AvdNotFound(String),
    AlreadyRunning(String),
    AlreadyInProgress(String),
    NotRunning(String),
    AdbUnavailable(String),
    CommandTimeout(String),
    ProcessFailed(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SdkNotFound => write!(
                f,
                "Android SDK not found. Install Android Studio or set ANDROID_HOME to your SDK folder."
            ),
            Self::EmulatorExecutableNotFound => write!(
                f,
                "Android Emulator not found. Install the \"Android Emulator\" package from the SDK Manager."
            ),
            Self::AdbExecutableNotFound => write!(
                f,
                "ADB not found. Install the \"Android SDK Platform-Tools\" package from the SDK Manager."
            ),
            Self::InvalidSdkPath(detail) => write!(f, "{detail}"),
            Self::SettingsFailed(detail) => write!(f, "Could not save settings: {detail}"),
            Self::AvdNotFound(name) => write!(f, "Emulator \"{name}\" does not exist."),
            Self::AlreadyRunning(name) => write!(f, "Emulator \"{name}\" is already running."),
            Self::AlreadyInProgress(name) => {
                write!(f, "Emulator \"{name}\" is already starting or stopping.")
            }
            Self::NotRunning(name) => write!(f, "Emulator \"{name}\" is not running."),
            Self::AdbUnavailable(detail) => write!(f, "ADB server is unavailable: {detail}"),
            Self::CommandTimeout(what) => write!(f, "Timed out while {what}."),
            Self::ProcessFailed(detail) => write!(f, "{detail}"),
        }
    }
}

impl std::error::Error for AppError {}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}
