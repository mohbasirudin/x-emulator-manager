# Android Emulator Manager

A small Windows desktop app that lists your Android Virtual Devices (AVDs) and starts or stops each one with a single click.

- Lists every AVD from `emulator -list-avds`
- Shows each emulator's status: **Stopped**, **Starting**, **Running**, **Stopping** or **Error**
- **Run** launches `emulator -avd <name>` as an independent process. The emulator keeps running if you close the app.
- **Stop** runs `adb -s <serial> emu kill` for that one emulator only
- Statuses refresh automatically every 3 seconds. Use **Refresh** to update them right away.
- Emulators started outside the app (from Android Studio or the command line) are detected too

## Technology Stack

| Layer    | Technology                                                       |
| -------- | ---------------------------------------------------------------- |
| Desktop  | Tauri 2, Rust (Tokio for async process execution)                |
| Frontend | React 19, TypeScript, Vite, Tailwind CSS 4, Lucide icons         |
| Android  | Android Emulator CLI (`emulator`), Android Debug Bridge (`adb`)  |

## Prerequisites

- Windows 10/11 (x64) with [Microsoft Edge WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) (included with Windows 11)
- Android SDK with these packages installed (Android Studio → SDK Manager):
  - **Android Emulator**
  - **Android SDK Platform-Tools**
- At least one AVD (Android Studio → Device Manager)

For development, you also need:

- [Rust](https://rustup.rs/) (stable, MSVC toolchain)
- [Node.js](https://nodejs.org/) 20+ and [pnpm](https://pnpm.io/)
- [Tauri prerequisites for Windows](https://tauri.app/start/prerequisites/) (Microsoft C++ Build Tools)

## Installation

Run one of the generated installers (see [Production Build](#production-build)):

- `Android Emulator Manager_<version>_x64-setup.exe` (NSIS)
- `Android Emulator Manager_<version>_x64_en-US.msi` (MSI)

## Development

```bash
pnpm install        # install frontend dependencies
pnpm tauri dev      # run the app with hot reload
```

Other useful commands:

```bash
pnpm build                          # type-check and build the frontend only
cd src-tauri && cargo test          # Rust unit tests
cd src-tauri && cargo clippy --all-targets
```

### Tests against a real emulator

Some tests launch and stop the **first installed AVD** and need a working Android SDK. They are ignored by default:

```bash
cd src-tauri
cargo test -- --ignored --test-threads=1 --nocapture
```

They cover launch → Starting → Running, duplicate launch protection, detecting an emulator started elsewhere, stop → Stopped, and an emulator that closes during startup being reported as an error.

## Production Build

```bash
pnpm tauri build
```

Output, under `src-tauri/target/release/`:

- `android-emulator-manager.exe`: the standalone app
- `bundle/nsis/Android Emulator Manager_<version>_x64-setup.exe`
- `bundle/msi/Android Emulator Manager_<version>_x64_en-US.msi`

## Android SDK Configuration

### Choosing an SDK in the app

Click the **gear icon** in the header to open the Android SDK panel:

- **Auto-detect** (default) uses the detection order below.
- **Add SDK folder** adds any SDK folder and makes it active. The folder must contain `emulator\emulator.exe` and `platform-tools\adb.exe`. If you pick one of those subfolders by mistake, the app uses the SDK root.
- Select an entry to switch SDKs. Folders that no longer exist or are missing tools are marked in red and can't be selected.
- Use the trash icon to remove a folder. If you remove the active one, the app goes back to Auto-detect.

Only one SDK is active at a time. All SDKs read the same AVDs (from `%USERPROFILE%\.android\avd`), so switching SDKs changes which `emulator.exe` and `adb.exe` are used, not which AVDs are listed.

The list is saved in `%APPDATA%\com.basirudin.xemulatormanager\settings.json`.

### Automatic detection

The app looks for the SDK in this order and uses the first location that contains both `emulator\emulator.exe` and `platform-tools\adb.exe`:

1. `ANDROID_HOME` environment variable
2. `ANDROID_SDK_ROOT` environment variable
3. The default location: `%LOCALAPPDATA%\Android\Sdk`
4. `emulator.exe` and `adb.exe` found on `PATH`

The SDK path in use is shown at the bottom of the window.

To use a custom SDK location, set `ANDROID_HOME` (System Properties → Environment Variables), then restart the app:

```powershell
setx ANDROID_HOME "D:\Android\Sdk"
```

## How Status Is Determined

| Status   | Meaning                                                                         | Action    |
| -------- | ------------------------------------------------------------------------------- | --------- |
| Stopped  | Not attached to ADB                                                             | Run       |
| Starting | Launched, or attached to ADB while `sys.boot_completed` is not yet `1`          | Disabled  |
| Running  | Attached to ADB and `getprop sys.boot_completed` returns `1`                    | Stop      |
| Stopping | `emu kill` sent, waiting for the emulator to leave ADB                          | Disabled  |
| Error    | Exited during startup, or did not finish booting within 5 minutes               | Retry     |

Running emulators are matched to AVD names through `adb -s <serial> emu avd name`, falling back to the `ro.boot.qemu.avd_name` property. Serials and ports are never assumed.

## Troubleshooting

**"Android SDK not found"**
Install Android Studio, or set `ANDROID_HOME` to your SDK folder, then click Refresh.

**"Android Emulator not found" / "ADB not found"**
Install the *Android Emulator* or *Android SDK Platform-Tools* package from Android Studio's SDK Manager.

**"No emulators found"**
Create an AVD in Android Studio's Device Manager, then click Refresh.

**"ADB server is unavailable"**
Another program might be holding port 5037, or ADB may have crashed. Run `adb kill-server` followed by `adb start-server`, then click Refresh.

**Emulator shows Error right after Run**
The message includes the emulator's last reported error. The full output of each launch is saved at
`%TEMP%\android-emulator-manager\<avd_name>.log`. Common causes: hardware acceleration (Hyper-V / WHPX) is not enabled, there is not enough free RAM or disk space, or a stale lock remains from a crashed emulator. For a stale lock, cold boot or wipe the AVD from Device Manager.

**Emulator stays in Starting**
First boots after creating an AVD can take several minutes. If boot doesn't finish within 5 minutes, the status changes to Error.

**Stop times out**
The emulator might be busy saving its Quick Boot snapshot. Wait a moment and click Refresh. If it is still running, close the emulator window directly.
