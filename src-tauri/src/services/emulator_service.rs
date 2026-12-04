//! Emulator listing, launching, stopping and status tracking.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tokio::task::JoinSet;

use super::{adb_service, process_error, run_command};
use crate::models::emulator::{
    AndroidSdkInfo, AppError, EmulatorInfo, EmulatorStatus, RunningEmulator,
};

const LIST_AVDS_TIMEOUT: Duration = Duration::from_secs(15);
/// Maximum time from launch until `sys.boot_completed` must report `1`.
const BOOT_TIMEOUT: Duration = Duration::from_secs(5 * 60);
/// Maximum time to wait for an emulator to disappear from ADB after `emu kill`.
const STOP_TIMEOUT: Duration = Duration::from_secs(30);
const STOP_POLL_INTERVAL: Duration = Duration::from_millis(500);
/// Re-send `emu kill` once if the emulator is still attached after this long.
const STOP_RETRY_AFTER: Duration = Duration::from_secs(10);

/// An emulator process launched by this application that has not finished booting yet.
struct LaunchRecord {
    process: Child,
    launched_at: Instant,
    log_path: Option<PathBuf>,
}

/// Information about an ADB serial that does not change while the emulator stays online.
#[derive(Default, Clone)]
struct CachedDevice {
    avd_name: Option<String>,
    boot_completed: bool,
}

#[derive(Default)]
struct ManagerState {
    launches: HashMap<String, LaunchRecord>,
    stopping: HashSet<String>,
    errors: HashMap<String, String>,
    devices_by_serial: HashMap<String, CachedDevice>,
}

/// Tracks emulator operations across Tauri command invocations.
#[derive(Default)]
pub struct EmulatorManager {
    state: Mutex<ManagerState>,
}

impl EmulatorManager {
    /// Returns every installed AVD with its current status.
    pub async fn get_emulators(&self, sdk: &AndroidSdkInfo) -> Result<Vec<EmulatorInfo>, AppError> {
        let avd_names = list_avds(&sdk.emulator_path).await?;
        let running = self.list_running_emulators(&sdk.adb_path).await?;
        Ok(self.resolve_statuses(&avd_names, &running))
    }

    /// Returns the status of a single AVD.
    pub async fn get_emulator_status(
        &self,
        sdk: &AndroidSdkInfo,
        name: &str,
    ) -> Result<EmulatorInfo, AppError> {
        self.get_emulators(sdk)
            .await?
            .into_iter()
            .find(|emulator| emulator.name == name)
            .ok_or_else(|| AppError::AvdNotFound(name.to_string()))
    }

    /// Starts `emulator -avd <name>` as an independent process and returns immediately.
    pub async fn launch_emulator(
        &self,
        sdk: &AndroidSdkInfo,
        name: &str,
    ) -> Result<EmulatorInfo, AppError> {
        // Only names reported by the SDK are accepted, so arbitrary input never reaches the CLI.
        let avd_names = list_avds(&sdk.emulator_path).await?;
        if !avd_names.iter().any(|avd| avd == name) {
            return Err(AppError::AvdNotFound(name.to_string()));
        }
        self.ensure_no_operation_in_progress(name)?;

        // If ADB is unavailable the emulator can still be launched; the emulator itself
        // refuses to start an AVD that is already running.
        if let Ok(running) = self.list_running_emulators(&sdk.adb_path).await
            && running
                .iter()
                .any(|emulator| emulator.avd_name.as_deref() == Some(name))
        {
            return Err(AppError::AlreadyRunning(name.to_string()));
        }

        let mut state = self.lock_state();
        // Re-check under the lock so concurrent clicks cannot launch the AVD twice.
        if state.launches.contains_key(name) || state.stopping.contains(name) {
            return Err(AppError::AlreadyInProgress(name.to_string()));
        }
        let log_path = launch_log_path(name);
        let process = spawn_emulator_process(&sdk.emulator_path, name, log_path.as_deref())?;
        state.errors.remove(name);
        state.launches.insert(
            name.to_string(),
            LaunchRecord {
                process,
                launched_at: Instant::now(),
                log_path,
            },
        );

        Ok(EmulatorInfo {
            name: name.to_string(),
            status: EmulatorStatus::Starting,
            serial: None,
            error_message: None,
        })
    }

    /// Stops one emulator with `adb -s <serial> emu kill` and waits until it is gone.
    pub async fn stop_emulator(
        &self,
        sdk: &AndroidSdkInfo,
        name: &str,
    ) -> Result<EmulatorInfo, AppError> {
        let running = self.list_running_emulators(&sdk.adb_path).await?;
        let serial = running
            .iter()
            .find(|emulator| emulator.avd_name.as_deref() == Some(name))
            .map(|emulator| emulator.serial.clone())
            .ok_or_else(|| AppError::NotRunning(name.to_string()))?;

        {
            let mut state = self.lock_state();
            if !state.stopping.insert(name.to_string()) {
                return Err(AppError::AlreadyInProgress(name.to_string()));
            }
        }

        let result = stop_and_wait(&sdk.adb_path, &serial).await;

        let mut state = self.lock_state();
        state.stopping.remove(name);
        match result {
            Ok(()) => {
                state.launches.remove(name);
                state.errors.remove(name);
                state.devices_by_serial.remove(&serial);
                Ok(EmulatorInfo {
                    name: name.to_string(),
                    status: EmulatorStatus::Stopped,
                    serial: None,
                    error_message: None,
                })
            }
            Err(error) => Err(error),
        }
    }

    fn ensure_no_operation_in_progress(&self, name: &str) -> Result<(), AppError> {
        let state = self.lock_state();
        if state.launches.contains_key(name) || state.stopping.contains(name) {
            return Err(AppError::AlreadyInProgress(name.to_string()));
        }
        Ok(())
    }

    /// Lists emulators attached to ADB and resolves their AVD names and boot state.
    async fn list_running_emulators(&self, adb: &Path) -> Result<Vec<RunningEmulator>, AppError> {
        let devices = adb_service::list_emulator_devices(adb).await?;

        // Serials can be reused by a different AVD later, so keep cached data only for
        // emulators that are still online.
        let cached: HashMap<String, CachedDevice> = {
            let mut state = self.lock_state();
            state.devices_by_serial.retain(|serial, _| {
                devices
                    .iter()
                    .any(|device| &device.serial == serial && device.is_online())
            });
            state.devices_by_serial.clone()
        };

        let mut queries = JoinSet::new();
        for device in devices {
            let adb = adb.to_path_buf();
            let mut info = cached.get(&device.serial).cloned().unwrap_or_default();
            queries.spawn(async move {
                if info.avd_name.is_none() {
                    info.avd_name = adb_service::get_avd_name(&adb, &device.serial).await;
                }
                if !info.boot_completed && device.is_online() {
                    info.boot_completed =
                        adb_service::is_boot_completed(&adb, &device.serial).await;
                }
                (device, info)
            });
        }

        let mut running = Vec::new();
        while let Some(joined) = queries.join_next().await {
            let Ok((device, info)) = joined else { continue };
            if device.is_online() && info.avd_name.is_some() {
                self.lock_state()
                    .devices_by_serial
                    .insert(device.serial.clone(), info.clone());
            }
            running.push(RunningEmulator {
                serial: device.serial,
                avd_name: info.avd_name,
                boot_completed: info.boot_completed,
            });
        }
        running.sort_by(|a, b| a.serial.cmp(&b.serial));
        Ok(running)
    }

    /// Combines the AVD list, ADB state and in-flight operations into one status per AVD.
    fn resolve_statuses(
        &self,
        avd_names: &[String],
        running: &[RunningEmulator],
    ) -> Vec<EmulatorInfo> {
        let mut state = self.lock_state();
        state.launches.retain(|name, _| avd_names.contains(name));
        state.errors.retain(|name, _| avd_names.contains(name));

        avd_names
            .iter()
            .map(|name| {
                let instance = running
                    .iter()
                    .find(|emulator| emulator.avd_name.as_deref() == Some(name.as_str()));
                let serial = instance.map(|emulator| emulator.serial.clone());
                let (status, error_message) = resolve_status(&mut state, name, instance);
                EmulatorInfo {
                    name: name.clone(),
                    status,
                    serial,
                    error_message,
                }
            })
            .collect()
    }

    fn lock_state(&self) -> std::sync::MutexGuard<'_, ManagerState> {
        // A poisoned lock only means another command panicked; the data is still usable.
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn resolve_status(
    state: &mut ManagerState,
    name: &str,
    instance: Option<&RunningEmulator>,
) -> (EmulatorStatus, Option<String>) {
    if state.stopping.contains(name) {
        return (EmulatorStatus::Stopping, None);
    }

    if instance.is_some_and(|emulator| emulator.boot_completed) {
        // Fully booted: no longer track the launch, ADB is the source of truth from now on.
        state.launches.remove(name);
        state.errors.remove(name);
        return (EmulatorStatus::Running, None);
    }

    if let Some(launch) = state.launches.get_mut(name) {
        let failure = match launch.process.try_wait() {
            Ok(Some(exit_status)) => Some(startup_exit_message(
                exit_status,
                launch.log_path.as_deref(),
            )),
            Ok(None) if launch.launched_at.elapsed() > BOOT_TIMEOUT => Some(format!(
                "Emulator did not finish booting within {} minutes.",
                BOOT_TIMEOUT.as_secs() / 60
            )),
            Ok(None) => None,
            Err(error) => Some(format!("Could not check the emulator process: {error}")),
        };
        return match failure {
            Some(message) => {
                state.launches.remove(name);
                state.errors.insert(name.to_string(), message.clone());
                (EmulatorStatus::Error, Some(message))
            }
            None => (EmulatorStatus::Starting, None),
        };
    }

    if let Some(message) = state.errors.get(name) {
        return (EmulatorStatus::Error, Some(message.clone()));
    }
    if instance.is_some() {
        // Started outside this app and still booting.
        return (EmulatorStatus::Starting, None);
    }
    (EmulatorStatus::Stopped, None)
}

/// Runs `emulator -list-avds` and returns the AVD names.
async fn list_avds(emulator: &Path) -> Result<Vec<String>, AppError> {
    let output = run_command(
        emulator,
        ["-list-avds"],
        LIST_AVDS_TIMEOUT,
        "listing emulators",
    )
    .await?;
    if !output.success {
        return Err(AppError::ProcessFailed(format!(
            "Could not list emulators: {}",
            output
                .stderr
                .lines()
                .next()
                .unwrap_or("unknown error")
                .trim()
        )));
    }
    Ok(parse_avd_list(&output.stdout))
}

/// AVD names only contain letters, digits, `.`, `_` and `-`; any other line is log noise.
fn parse_avd_list(output: &str) -> Vec<String> {
    output
        .lines()
        .map(str::trim)
        .filter(|line| {
            !line.is_empty()
                && line
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        })
        .map(str::to_string)
        .collect()
}

fn spawn_emulator_process(
    emulator: &Path,
    name: &str,
    log_path: Option<&Path>,
) -> Result<Child, AppError> {
    let mut command = Command::new(emulator);
    command.arg("-avd").arg(name).stdin(Stdio::null());

    // Output goes to a file rather than a pipe so the emulator never depends on this
    // app staying alive to drain its output.
    match log_path.and_then(|path| File::create(path).ok()) {
        Some(log_file) => match log_file.try_clone() {
            Ok(stderr_file) => {
                command.stdout(log_file).stderr(stderr_file);
            }
            Err(_) => {
                command.stdout(log_file).stderr(Stdio::null());
            }
        },
        None => {
            command.stdout(Stdio::null()).stderr(Stdio::null());
        }
    }
    if let Some(emulator_directory) = emulator.parent() {
        command.current_dir(emulator_directory);
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(super::CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    }

    command
        .spawn()
        .map_err(|error| process_error(emulator, &error))
}

async fn stop_and_wait(adb: &Path, serial: &str) -> Result<(), AppError> {
    adb_service::kill_emulator(adb, serial).await?;

    let started = Instant::now();
    let mut resent = false;
    while started.elapsed() < STOP_TIMEOUT {
        tokio::time::sleep(STOP_POLL_INTERVAL).await;
        let devices = adb_service::list_emulator_devices(adb).await?;
        if !devices.iter().any(|device| device.serial == serial) {
            return Ok(());
        }
        // The console occasionally drops the request; asking the same serial again is harmless.
        if !resent && started.elapsed() > STOP_RETRY_AFTER {
            resent = true;
            let _ = adb_service::kill_emulator(adb, serial).await;
        }
    }
    Err(AppError::CommandTimeout(format!(
        "waiting for {serial} to stop"
    )))
}

fn launch_log_path(name: &str) -> Option<PathBuf> {
    let directory = std::env::temp_dir().join("android-emulator-manager");
    fs::create_dir_all(&directory).ok()?;
    Some(directory.join(format!("{name}.log")))
}

fn startup_exit_message(exit_status: ExitStatus, log_path: Option<&Path>) -> String {
    let summary = match exit_status.code() {
        Some(0) => "Emulator closed before it finished booting.".to_string(),
        Some(code) => format!("Emulator exited unexpectedly during startup (exit code {code})."),
        None => "Emulator exited unexpectedly during startup.".to_string(),
    };
    match log_path.and_then(last_error_line) {
        Some(detail) => format!("{summary} {detail}"),
        None => summary,
    }
}

/// Extracts the most recent error reported in the emulator's output log.
fn last_error_line(log_path: &Path) -> Option<String> {
    let bytes = fs::read(log_path).ok()?;
    let log = String::from_utf8_lossy(&bytes);
    let line = log.lines().rev().find(|line| {
        line.starts_with("ERROR") || line.starts_with("FATAL") || line.starts_with("PANIC")
    })?;
    let message = line.split_once('|').map_or(line, |(_, rest)| rest).trim();
    let message = message.strip_prefix("PANIC:").unwrap_or(message).trim();
    Some(message.chars().take(240).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_avd_list_and_skips_log_noise() {
        let output = "INFO    | Storing crashdata in: C:\\Temp\\crash\r\n\
                      Medium_Phone_API_37.0\r\n\
                      Pixel_7\r\n\
                      \r\n";
        assert_eq!(
            parse_avd_list(output),
            vec!["Medium_Phone_API_37.0", "Pixel_7"]
        );
    }

    #[test]
    fn parses_empty_avd_list() {
        assert!(parse_avd_list("").is_empty());
    }

    #[test]
    fn extracts_last_error_from_log() {
        let path = std::env::temp_dir().join("aem-test-log.txt");
        fs::write(
            &path,
            "INFO         | Android emulator version 36\n\
             ERROR        | first problem\n\
             PANIC: Missing emulator engine program for 'x86' CPU.\n",
        )
        .unwrap();
        assert_eq!(
            last_error_line(&path).as_deref(),
            Some("Missing emulator engine program for 'x86' CPU.")
        );
        fs::remove_file(path).ok();
    }

    #[test]
    fn booted_instance_is_running_and_unknown_instance_is_starting() {
        let mut state = ManagerState::default();
        let booted = RunningEmulator {
            serial: "emulator-5554".into(),
            avd_name: Some("Pixel_7".into()),
            boot_completed: true,
        };
        let booting = RunningEmulator {
            boot_completed: false,
            ..booted.clone()
        };
        assert_eq!(
            resolve_status(&mut state, "Pixel_7", Some(&booted)).0,
            EmulatorStatus::Running
        );
        assert_eq!(
            resolve_status(&mut state, "Pixel_7", Some(&booting)).0,
            EmulatorStatus::Starting
        );
        assert_eq!(
            resolve_status(&mut state, "Pixel_7", None).0,
            EmulatorStatus::Stopped
        );

        state.stopping.insert("Pixel_7".into());
        assert_eq!(
            resolve_status(&mut state, "Pixel_7", Some(&booted)).0,
            EmulatorStatus::Stopping
        );

        state.stopping.clear();
        state.errors.insert("Pixel_7".into(), "boom".into());
        assert_eq!(
            resolve_status(&mut state, "Pixel_7", None),
            (EmulatorStatus::Error, Some("boom".into()))
        );
    }

    /// End-to-end checks against the real Android SDK. They launch and stop the first
    /// installed AVD, so they are ignored by default:
    /// `cargo test -- --ignored --test-threads=1`
    mod real_sdk {
        use super::*;
        use crate::services::android_sdk::detect_android_sdk;

        async fn status_of(
            manager: &EmulatorManager,
            sdk: &AndroidSdkInfo,
            name: &str,
        ) -> EmulatorInfo {
            manager
                .get_emulator_status(sdk, name)
                .await
                .expect("status")
        }

        async fn wait_for(
            manager: &EmulatorManager,
            sdk: &AndroidSdkInfo,
            name: &str,
            wanted: EmulatorStatus,
            timeout: Duration,
        ) -> EmulatorInfo {
            let deadline = Instant::now() + timeout;
            loop {
                let info = status_of(manager, sdk, name).await;
                if info.status == wanted || Instant::now() > deadline {
                    return info;
                }
                tokio::time::sleep(Duration::from_secs(3)).await;
            }
        }

        #[tokio::test]
        #[ignore]
        async fn launch_boot_and_stop_lifecycle() {
            let sdk = detect_android_sdk().expect("SDK");
            let manager = EmulatorManager::default();
            let emulators = manager.get_emulators(&sdk).await.expect("list");
            let name = emulators.first().expect("at least one AVD").name.clone();
            assert_eq!(
                status_of(&manager, &sdk, &name).await.status,
                EmulatorStatus::Stopped
            );

            let launched = manager.launch_emulator(&sdk, &name).await.expect("launch");
            assert_eq!(launched.status, EmulatorStatus::Starting);
            assert_eq!(
                manager.launch_emulator(&sdk, &name).await.unwrap_err(),
                AppError::AlreadyInProgress(name.clone())
            );
            assert_eq!(
                status_of(&manager, &sdk, &name).await.status,
                EmulatorStatus::Starting
            );

            let started = Instant::now();
            let running =
                wait_for(&manager, &sdk, &name, EmulatorStatus::Running, BOOT_TIMEOUT).await;
            println!("booted in {:?} as {:?}", started.elapsed(), running.serial);
            assert_eq!(running.status, EmulatorStatus::Running);
            assert!(running.serial.is_some());

            // A fresh manager (like an app restart) must detect the running emulator.
            let fresh = EmulatorManager::default();
            assert_eq!(
                status_of(&fresh, &sdk, &name).await.status,
                EmulatorStatus::Running
            );
            assert_eq!(
                fresh.launch_emulator(&sdk, &name).await.unwrap_err(),
                AppError::AlreadyRunning(name.clone())
            );

            let stopped = manager.stop_emulator(&sdk, &name).await.expect("stop");
            assert_eq!(stopped.status, EmulatorStatus::Stopped);
            assert_eq!(
                status_of(&manager, &sdk, &name).await.status,
                EmulatorStatus::Stopped
            );
            assert_eq!(
                manager.stop_emulator(&sdk, &name).await.unwrap_err(),
                AppError::NotRunning(name.clone())
            );
        }

        #[tokio::test]
        #[ignore]
        async fn emulator_closing_during_startup_is_reported_as_error() {
            let sdk = detect_android_sdk().expect("SDK");
            let manager = EmulatorManager::default();
            let name = manager.get_emulators(&sdk).await.expect("list")[0]
                .name
                .clone();
            manager.launch_emulator(&sdk, &name).await.expect("launch");

            // Wait for the emulator to attach to ADB, then kill it behind the manager's back.
            let deadline = Instant::now() + Duration::from_secs(120);
            let serial = loop {
                let info = status_of(&manager, &sdk, &name).await;
                if let Some(serial) = info.serial {
                    break serial;
                }
                assert!(Instant::now() < deadline, "emulator never attached to ADB");
                tokio::time::sleep(Duration::from_millis(500)).await;
            };
            adb_service::kill_emulator(&sdk.adb_path, &serial)
                .await
                .expect("kill");

            let info = wait_for(
                &manager,
                &sdk,
                &name,
                EmulatorStatus::Error,
                Duration::from_secs(60),
            )
            .await;
            println!("error message: {:?}", info.error_message);
            assert_eq!(info.status, EmulatorStatus::Error);
            assert!(info.error_message.is_some());
        }
    }
}
