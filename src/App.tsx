import { useEffect, useState } from "react";
import { RefreshCw, Settings, TriangleAlert } from "lucide-react";
import { EmulatorRow } from "./components/EmulatorRow";
import { MiddleEllipsis } from "./components/MiddleEllipsis";
import { SdkSettingsDialog } from "./components/SdkSettingsDialog";
import { useEmulators } from "./hooks/useEmulators";
import { detectAndroidSdk } from "./lib/emulatorApi";
import type { AndroidSdkInfo } from "./types/emulator";

function App() {
  const { emulators, loadError, hasLoaded, isRefreshing, refresh, launch, stop } = useEmulators();
  const [sdk, setSdk] = useState<AndroidSdkInfo | null>(null);
  const [isSdkPanelOpen, setIsSdkPanelOpen] = useState(false);
  const [sdkRevision, setSdkRevision] = useState(0);

  // Re-resolve the active SDK when loading recovers or fails, or the user picks another SDK.
  useEffect(() => {
    detectAndroidSdk()
      .then(setSdk)
      .catch(() => setSdk(null));
  }, [loadError, sdkRevision]);

  const handleSdkChanged = () => {
    setSdkRevision((revision) => revision + 1);
    void refresh();
  };

  const headerButton =
    "inline-flex size-7 shrink-0 items-center justify-center rounded-md text-neutral-700 transition-colors hover:bg-neutral-100 focus-visible:outline-2 focus-visible:outline-blue-500 disabled:cursor-not-allowed disabled:opacity-50 dark:text-neutral-300 dark:hover:bg-neutral-800";

  return (
    <div className="flex h-screen flex-col">
      <header className="flex items-center justify-between gap-3 border-b border-neutral-200 px-4 py-3 dark:border-neutral-800">
        <h1 className="min-w-0 flex-1 text-sm font-semibold">
          <MiddleEllipsis text="Android Emulator Manager" />
        </h1>
        <div className="flex shrink-0 items-center gap-1">
          <button
            type="button"
            onClick={() => setIsSdkPanelOpen((open) => !open)}
            aria-label="Android SDK settings"
            aria-expanded={isSdkPanelOpen}
            title="Android SDK settings"
            className={`${headerButton} ${isSdkPanelOpen ? "bg-neutral-100 dark:bg-neutral-800" : ""}`}
          >
            <Settings className="size-3.5" aria-hidden />
          </button>
          <button
            type="button"
            onClick={() => void refresh()}
            disabled={isRefreshing}
            aria-label="Refresh"
            title="Refresh"
            className={headerButton}
          >
            <RefreshCw className={`size-3.5 ${isRefreshing ? "animate-spin" : ""}`} aria-hidden />
          </button>
        </div>
      </header>

      {isSdkPanelOpen && (
        <SdkSettingsDialog onClose={() => setIsSdkPanelOpen(false)} onSdkChanged={handleSdkChanged} />
      )}

      {loadError && (
        <div
          role="alert"
          className="flex items-start gap-2 border-b border-red-200 bg-red-50 px-4 py-2.5 text-xs text-red-700 dark:border-red-900/60 dark:bg-red-950/40 dark:text-red-300"
        >
          <TriangleAlert className="mt-px size-3.5 shrink-0" aria-hidden />
          <span>{loadError}</span>
        </div>
      )}

      <main className="flex-1 overflow-y-auto">
        {!hasLoaded ? (
          <p className="px-4 py-6 text-center text-xs text-neutral-500">Loading emulators…</p>
        ) : emulators.length === 0 ? (
          !loadError && (
            <div className="px-4 py-8 text-center text-xs text-neutral-500 dark:text-neutral-400">
              <p className="font-medium text-neutral-700 dark:text-neutral-300">No emulators found</p>
              <p className="mt-1">Create an Android Virtual Device in Android Studio's Device Manager, then refresh.</p>
            </div>
          )
        ) : (
          <ul className="divide-y divide-neutral-200 dark:divide-neutral-800">
            {emulators.map((emulator) => (
              <EmulatorRow key={emulator.name} emulator={emulator} onLaunch={launch} onStop={stop} />
            ))}
          </ul>
        )}
      </main>

      {sdk && (
        <footer
          className="border-t border-neutral-200 px-4 py-1.5 text-[11px] text-neutral-500 dark:border-neutral-800 dark:text-neutral-400"
        >
          <MiddleEllipsis text={`SDK: ${sdk.sdkRoot ?? sdk.emulatorPath}`} />
        </footer>
      )}
    </div>
  );
}

export default App;
