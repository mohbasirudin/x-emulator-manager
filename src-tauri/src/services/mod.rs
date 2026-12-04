pub mod adb_service;
pub mod android_sdk;
pub mod emulator_service;
pub mod settings_store;

use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

use crate::models::emulator::AppError;

/// Prevents a console window from flashing up for every child process on Windows.
#[cfg(windows)]
pub(crate) const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Output of a finished command.
pub(crate) struct CommandOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Runs an executable with discrete arguments (never through a shell) and waits for it,
/// killing it if it does not finish within `timeout`.
pub(crate) async fn run_command<I, S>(
    program: &Path,
    args: I,
    timeout: Duration,
    description: &str,
) -> Result<CommandOutput, AppError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);

    let output = tokio::time::timeout(timeout, command.output())
        .await
        .map_err(|_| AppError::CommandTimeout(description.to_string()))?
        .map_err(|error| process_error(program, &error))?;

    Ok(CommandOutput {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// Converts a process spawn error into a user-facing message.
pub(crate) fn process_error(program: &Path, error: &io::Error) -> AppError {
    let program_name = program
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| program.display().to_string());
    match error.kind() {
        io::ErrorKind::NotFound => {
            AppError::ProcessFailed(format!("Could not find {program_name}."))
        }
        io::ErrorKind::PermissionDenied => {
            AppError::ProcessFailed(format!("Permission denied while running {program_name}."))
        }
        _ => AppError::ProcessFailed(format!("Failed to run {program_name}: {error}")),
    }
}
