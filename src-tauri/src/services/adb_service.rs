//! Thin wrappers around the `adb` commands used to inspect and stop emulators.

use std::path::Path;
use std::time::Duration;

use super::run_command;
use crate::models::emulator::AppError;

const ADB_TIMEOUT: Duration = Duration::from_secs(10);
/// Starting the ADB server for the first time can take a few seconds.
const ADB_DEVICES_TIMEOUT: Duration = Duration::from_secs(20);

/// An emulator entry from `adb devices -l`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdbDevice {
    pub serial: String,
    /// ADB connection state, e.g. `device` or `offline`.
    pub state: String,
}

impl AdbDevice {
    pub fn is_online(&self) -> bool {
        self.state == "device"
    }
}

/// Lists emulator instances currently attached to ADB.
pub async fn list_emulator_devices(adb: &Path) -> Result<Vec<AdbDevice>, AppError> {
    let output = run_command(
        adb,
        ["devices", "-l"],
        ADB_DEVICES_TIMEOUT,
        "listing ADB devices",
    )
    .await?;
    if !output.success {
        return Err(AppError::AdbUnavailable(first_meaningful_line(
            &output.stderr,
        )));
    }
    Ok(parse_emulator_devices(&output.stdout))
}

/// Resolves the AVD name of a running emulator.
///
/// Uses the emulator console (`adb emu avd name`) and falls back to the
/// system properties the emulator sets inside the guest.
pub async fn get_avd_name(adb: &Path, serial: &str) -> Option<String> {
    if let Ok(output) = run_command(
        adb,
        ["-s", serial, "emu", "avd", "name"],
        ADB_TIMEOUT,
        "reading the emulator name",
    )
    .await
        && output.success
        && let Some(name) = parse_console_avd_name(&output.stdout)
    {
        return Some(name);
    }

    for property in ["ro.boot.qemu.avd_name", "ro.kernel.qemu.avd_name"] {
        if let Ok(value) = get_property(adb, serial, property).await
            && !value.is_empty()
        {
            return Some(value);
        }
    }
    None
}

/// Returns `true` once `sys.boot_completed` is `1`.
pub async fn is_boot_completed(adb: &Path, serial: &str) -> bool {
    matches!(get_property(adb, serial, "sys.boot_completed").await, Ok(value) if value == "1")
}

/// Asks a single emulator to shut down via `adb -s <serial> emu kill`.
pub async fn kill_emulator(adb: &Path, serial: &str) -> Result<(), AppError> {
    let output = run_command(
        adb,
        ["-s", serial, "emu", "kill"],
        ADB_TIMEOUT,
        "sending the stop command",
    )
    .await?;
    let combined = format!("{}\n{}", output.stdout, output.stderr);
    if !output.success || combined.to_ascii_lowercase().contains("error") {
        return Err(AppError::ProcessFailed(format!(
            "Failed to stop {serial}: {}",
            first_meaningful_line(&combined)
        )));
    }
    Ok(())
}

async fn get_property(adb: &Path, serial: &str, property: &str) -> Result<String, AppError> {
    let output = run_command(
        adb,
        ["-s", serial, "shell", "getprop", property],
        ADB_TIMEOUT,
        "reading emulator properties",
    )
    .await?;
    if !output.success {
        return Err(AppError::ProcessFailed(first_meaningful_line(
            &output.stderr,
        )));
    }
    Ok(output.stdout.trim().to_string())
}

/// Parses `adb devices -l` output, keeping only emulator serials.
fn parse_emulator_devices(output: &str) -> Vec<AdbDevice> {
    output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('*') && !line.starts_with("List of"))
        .filter_map(|line| {
            let mut columns = line.split_whitespace();
            let serial = columns.next()?;
            let state = columns.next()?;
            serial.starts_with("emulator-").then(|| AdbDevice {
                serial: serial.to_string(),
                state: state.to_string(),
            })
        })
        .collect()
}

/// Parses the console reply to `avd name`, which is the name followed by `OK`.
fn parse_console_avd_name(output: &str) -> Option<String> {
    output
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && *line != "OK" && !line.starts_with("KO"))
        .filter(|line| !line.to_ascii_lowercase().starts_with("error"))
        .map(str::to_string)
}

fn first_meaningful_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('*'))
        .unwrap_or("unknown error")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_emulators_and_ignores_physical_devices() {
        let output = "* daemon not running; starting now at tcp:5037\n\
                      * daemon started successfully\n\
                      List of devices attached\n\
                      emulator-5554          device product:sdk_gphone64_x86_64 model:sdk_gphone64_x86_64 device:emu64xa transport_id:1\n\
                      emulator-5556          offline transport_id:2\n\
                      R58M12ABCDE            device usb:1-1 product:a51 model:SM_A515F transport_id:3\n";
        let devices = parse_emulator_devices(output);
        assert_eq!(
            devices,
            vec![
                AdbDevice {
                    serial: "emulator-5554".into(),
                    state: "device".into()
                },
                AdbDevice {
                    serial: "emulator-5556".into(),
                    state: "offline".into()
                },
            ]
        );
        assert!(devices[0].is_online());
        assert!(!devices[1].is_online());
    }

    #[test]
    fn parses_empty_device_list() {
        assert!(parse_emulator_devices("List of devices attached\r\n\r\n").is_empty());
    }

    #[test]
    fn parses_console_avd_name() {
        assert_eq!(
            parse_console_avd_name("Medium_Phone_API_37.0\r\nOK\r\n"),
            Some("Medium_Phone_API_37.0".to_string())
        );
        assert_eq!(parse_console_avd_name("OK\r\n"), None);
        assert_eq!(parse_console_avd_name("error: device offline\n"), None);
    }
}
