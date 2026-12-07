import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderPlus, Trash2, X } from "lucide-react";
import {
  addSdkPath,
  getSdkPaths,
  removeSdkPath,
  setActiveSdkPath,
  toErrorMessage,
} from "../lib/emulatorApi";
import type { SdkPathsOverview } from "../types/emulator";
import { MiddleEllipsis } from "./MiddleEllipsis";

interface SdkSettingsDialogProps {
  onClose: () => void;
  /** Called after the active SDK may have changed. */
  onSdkChanged: () => void;
}

const iconButton =
  "inline-flex size-7 shrink-0 items-center justify-center rounded-md text-neutral-500 transition-colors " +
  "hover:bg-neutral-100 hover:text-neutral-800 focus-visible:outline-2 focus-visible:outline-blue-500 " +
  "disabled:cursor-not-allowed disabled:opacity-50 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100";

export function SdkSettingsDialog({ onClose, onSdkChanged }: SdkSettingsDialogProps) {
  const [overview, setOverview] = useState<SdkPathsOverview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const [version, setVersion] = useState<string | null>(null);

  useEffect(() => {
    getVersion()
      .then(setVersion)
      .catch(() => setVersion(null));
  }, []);

  // Close on Escape.
  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [onClose]);

  useEffect(() => {
    getSdkPaths()
      .then(setOverview)
      .catch((reason) => setError(toErrorMessage(reason)));
  }, []);

  const apply = async (request: () => Promise<SdkPathsOverview>) => {
    setIsBusy(true);
    setError(null);
    try {
      setOverview(await request());
      onSdkChanged();
    } catch (reason) {
      setError(toErrorMessage(reason));
    } finally {
      setIsBusy(false);
    }
  };

  const chooseFolder = async () => {
    const selected = await open({ directory: true, title: "Select Android SDK folder" });
    if (typeof selected === "string") await apply(() => addSdkPath(selected));
  };

  const activePath = overview?.activeSdkPath ?? null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <section
        role="dialog"
        aria-modal="true"
        aria-labelledby="sdk-settings-title"
        className="flex max-h-full w-4/5 flex-col rounded-lg border border-neutral-200 bg-white px-4 py-3 shadow-xl dark:border-neutral-800 dark:bg-neutral-900"
      >
        <div className="mb-2 flex items-center justify-between">
          <h2 id="sdk-settings-title" className="text-sm font-semibold">
            Android SDK
          </h2>
          <button type="button" className={iconButton} onClick={onClose} aria-label="Close" title="Close">
            <X className="size-3.5" aria-hidden />
          </button>
        </div>

        {overview && (
          <ul className="-mx-1 flex min-h-0 flex-col gap-1 overflow-y-auto px-1" role="radiogroup" aria-label="Active Android SDK">
            <SdkOption
              label="Auto-detect"
              detail={overview.autoDetected?.sdkRoot ?? overview.autoDetected?.emulatorPath ?? overview.autoDetectError}
              isError={!overview.autoDetected}
              isActive={activePath === null}
              disabled={isBusy}
              onSelect={() => void apply(() => setActiveSdkPath(null))}
            />
            {overview.customPaths.map((entry) => (
              <SdkOption
                key={entry.path}
                label={entry.path}
                isPathLabel
                detail={entry.errorMessage}
                isError={!entry.isValid}
                isActive={activePath === entry.path}
                disabled={isBusy || !entry.isValid}
                onSelect={() => void apply(() => setActiveSdkPath(entry.path))}
                onRemove={() => void apply(() => removeSdkPath(entry.path))}
              />
            ))}
          </ul>
        )}

        {error && (
          <p className="mt-2 text-xs text-red-600 dark:text-red-400" role="alert">
            {error}
          </p>
        )}

        <div className="mt-4 flex items-center gap-2">
          {version && <span className="text-[11px] text-neutral-500 dark:text-neutral-400">Version {version}</span>}
          <button
            type="button"
            onClick={() => void chooseFolder()}
            disabled={isBusy}
            className="ml-auto inline-flex items-center gap-1.5 rounded-md border border-neutral-300 bg-white px-2.5 py-1 text-xs font-medium text-neutral-800 transition-colors hover:bg-neutral-100 focus-visible:outline-2 focus-visible:outline-blue-500 disabled:cursor-not-allowed disabled:opacity-50 dark:border-neutral-700 dark:bg-neutral-900 dark:text-neutral-100 dark:hover:bg-neutral-800"
          >
            <FolderPlus className="size-3.5" aria-hidden />
            Add SDK folder
          </button>
        </div>
      </section>
    </div>
  );
}

interface SdkOptionProps {
  label: string;
  /** Folder paths use a light weight; named options such as "Auto-detect" stay medium. */
  isPathLabel?: boolean;
  detail: string | null | undefined;
  isError: boolean;
  isActive: boolean;
  disabled: boolean;
  onSelect: () => void;
  onRemove?: () => void;
}

function SdkOption({ label, isPathLabel = false, detail, isError, isActive, disabled, onSelect, onRemove }: SdkOptionProps) {
  return (
    <li className="flex items-center gap-1">
      <button
        type="button"
        role="radio"
        aria-checked={isActive}
        disabled={disabled && !isActive}
        onClick={onSelect}
        className={`flex min-w-0 flex-1 items-start gap-2 rounded-md px-2 py-1.5 text-left transition-colors hover:bg-neutral-100 focus-visible:outline-2 focus-visible:outline-blue-500 disabled:cursor-not-allowed disabled:hover:bg-transparent dark:hover:bg-neutral-800 ${
          isActive ? "bg-white dark:bg-neutral-800/70" : ""
        }`}
      >
        <span
          className={`mt-0.5 size-3 shrink-0 rounded-full border ${
            isActive ? "border-4 border-blue-600 dark:border-blue-400" : "border-neutral-400 dark:border-neutral-600"
          }`}
          aria-hidden
        />
        <span className="flex min-w-0 flex-1 flex-col">
          <MiddleEllipsis text={label} className={`text-xs ${isPathLabel ? "font-light" : "font-medium"}`} />
          {detail && (
            <MiddleEllipsis
              text={detail}
             
              className={`text-[11px] ${isError ? "text-red-600 dark:text-red-400" : "text-neutral-500 dark:text-neutral-400"}`}
            />
          )}
        </span>
      </button>
      {onRemove && (
        <button type="button" className={iconButton} onClick={onRemove} aria-label="Remove" title={`Remove ${label}`}>
          <Trash2 className="size-3.5" aria-hidden />
        </button>
      )}
    </li>
  );
}
