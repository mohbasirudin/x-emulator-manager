import { invoke } from "@tauri-apps/api/core";
import type { AndroidSdkInfo, EmulatorInfo, SdkPathsOverview } from "../types/emulator";

export const detectAndroidSdk = () => invoke<AndroidSdkInfo>("detect_android_sdk");

export const getEmulators = () => invoke<EmulatorInfo[]>("get_emulators");

export const getEmulatorStatus = (name: string) =>
  invoke<EmulatorInfo>("get_emulator_status", { name });

export const launchEmulator = (name: string) => invoke<EmulatorInfo>("launch_emulator", { name });

export const stopEmulator = (name: string) => invoke<EmulatorInfo>("stop_emulator", { name });

export const getSdkPaths = () => invoke<SdkPathsOverview>("get_sdk_paths");

export const addSdkPath = (path: string) => invoke<SdkPathsOverview>("add_sdk_path", { path });

export const removeSdkPath = (path: string) => invoke<SdkPathsOverview>("remove_sdk_path", { path });

/** Pass `null` to switch back to automatic detection. */
export const setActiveSdkPath = (path: string | null) =>
  invoke<SdkPathsOverview>("set_active_sdk_path", { path });

/** Backend errors are serialized as plain user-facing strings. */
export function toErrorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "Something went wrong.";
}
