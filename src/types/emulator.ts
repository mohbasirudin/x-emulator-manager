/** Mirrors `EmulatorStatus` in src-tauri/src/models/emulator.rs. */
export type EmulatorStatus = "stopped" | "starting" | "running" | "stopping" | "error";

/** Mirrors `EmulatorInfo` in src-tauri/src/models/emulator.rs. */
export interface EmulatorInfo {
  name: string;
  status: EmulatorStatus;
  serial: string | null;
  errorMessage: string | null;
}

/** Mirrors `AndroidSdkInfo` in src-tauri/src/models/emulator.rs. */
export interface AndroidSdkInfo {
  sdkRoot: string | null;
  emulatorPath: string;
  adbPath: string;
  source: "ANDROID_HOME" | "ANDROID_SDK_ROOT" | "default" | "PATH" | "custom";
}

/** Mirrors `SdkPathEntry` in src-tauri/src/models/emulator.rs. */
export interface SdkPathEntry {
  path: string;
  isValid: boolean;
  errorMessage: string | null;
}

/** Mirrors `SdkPathsOverview` in src-tauri/src/models/emulator.rs. */
export interface SdkPathsOverview {
  autoDetected: AndroidSdkInfo | null;
  autoDetectError: string | null;
  customPaths: SdkPathEntry[];
  /** `null` means the auto-detected SDK is active. */
  activeSdkPath: string | null;
}
