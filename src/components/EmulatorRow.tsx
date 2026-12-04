import { Play, RotateCw, Square } from "lucide-react";
import type { EmulatorInfo } from "../types/emulator";
import { MiddleEllipsis } from "./MiddleEllipsis";
import { StatusIndicator } from "./StatusIndicator";

interface EmulatorRowProps {
  emulator: EmulatorInfo;
  onLaunch: (name: string) => void;
  onStop: (name: string) => void;
}

const buttonBase =
  "inline-flex size-7 shrink-0 items-center justify-center rounded-md border transition-colors " +
  "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-blue-500 " +
  "disabled:cursor-not-allowed disabled:opacity-50";

const runButton =
  `${buttonBase} border-neutral-300 bg-white text-neutral-800 hover:bg-neutral-100 ` +
  "dark:border-neutral-700 dark:bg-neutral-900 dark:text-neutral-100 dark:hover:bg-neutral-800";

const stopButton =
  `${buttonBase} border-red-300 bg-white text-red-700 hover:bg-red-50 ` +
  "dark:border-red-900 dark:bg-neutral-900 dark:text-red-400 dark:hover:bg-red-950";

const iconClass = "size-3.5";

export function EmulatorRow({ emulator, onLaunch, onStop }: EmulatorRowProps) {
  const { name, status, serial, errorMessage } = emulator;

  let action;
  if (status === "running" || status === "stopping") {
    action = (
      <button
        type="button"
        className={stopButton}
        disabled={status === "stopping"}
        onClick={() => onStop(name)}
        aria-label="Stop"
        title={`Stop ${name}`}
      >
        <Square className={iconClass} fill="currentColor" aria-hidden />
      </button>
    );
  } else if (status === "error") {
    action = (
      <button
        type="button"
        className={runButton}
        onClick={() => onLaunch(name)}
        aria-label="Retry"
        title={`Retry ${name}`}
      >
        <RotateCw className={iconClass} aria-hidden />
      </button>
    );
  } else {
    action = (
      <button
        type="button"
        className={runButton}
        disabled={status !== "stopped"}
        onClick={() => onLaunch(name)}
        aria-label="Run"
        title={`Run ${name}`}
      >
        <Play className={iconClass} fill="currentColor" aria-hidden />
      </button>
    );
  }

  return (
    <li className="flex flex-col gap-1 px-4 py-3">
      <div className="flex items-center gap-3">
        <div className="min-w-0 flex-1">
          <MiddleEllipsis text={name} className="text-sm font-medium" />
          {serial && <MiddleEllipsis text={serial} className="text-xs text-neutral-500 dark:text-neutral-400" />}
        </div>
        <StatusIndicator status={status} />
        {action}
      </div>
      {errorMessage && (
        <p className="text-xs text-red-600 dark:text-red-400" role="alert">
          {errorMessage}
        </p>
      )}
    </li>
  );
}
