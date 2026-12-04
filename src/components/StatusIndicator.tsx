import { LoaderCircle } from "lucide-react";
import type { EmulatorStatus } from "../types/emulator";

const STATUS_LABEL: Record<EmulatorStatus, string> = {
  stopped: "Stopped",
  starting: "Starting",
  running: "Running",
  stopping: "Stopping",
  error: "Error",
};

const STATUS_COLOR: Record<EmulatorStatus, string> = {
  stopped: "text-neutral-500 dark:text-neutral-400",
  starting: "text-blue-600 dark:text-blue-400",
  running: "text-green-600 dark:text-green-400",
  stopping: "text-orange-600 dark:text-orange-400",
  error: "text-red-600 dark:text-red-400",
};

export function StatusIndicator({ status }: { status: EmulatorStatus }) {
  const isBusy = status === "starting" || status === "stopping";
  return (
    <span className={`inline-flex items-center gap-1.5 text-xs font-medium ${STATUS_COLOR[status]}`}>
      {isBusy ? (
        <LoaderCircle className="size-3 animate-spin" aria-hidden />
      ) : (
        <span
          className={`size-2 rounded-full ${status === "stopped" ? "border border-current" : "bg-current"}`}
          aria-hidden
        />
      )}
      {STATUS_LABEL[status]}
    </span>
  );
}
