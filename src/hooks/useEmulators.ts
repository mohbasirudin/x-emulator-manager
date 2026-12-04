import { useCallback, useEffect, useRef, useState } from "react";
import { getEmulators, launchEmulator, stopEmulator, toErrorMessage } from "../lib/emulatorApi";
import type { EmulatorInfo, EmulatorStatus } from "../types/emulator";

const POLL_INTERVAL_MS = 3000;

export function useEmulators() {
  const [emulators, setEmulators] = useState<EmulatorInfo[]>([]);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [hasLoaded, setHasLoaded] = useState(false);
  const [isRefreshing, setIsRefreshing] = useState(false);
  // Status shown while a Run/Stop request is in flight, before the backend reports it.
  const [pendingStatus, setPendingStatus] = useState<Record<string, EmulatorStatus>>({});
  const [actionErrors, setActionErrors] = useState<Record<string, string>>({});

  // Every status request goes through this chain, so requests never overlap.
  const requestChain = useRef<Promise<void>>(Promise.resolve());
  const isMounted = useRef(true);

  const fetchStatuses = useCallback(async () => {
    try {
      const latest = await getEmulators();
      if (!isMounted.current) return;
      setEmulators(latest);
      setLoadError(null);
    } catch (error) {
      if (isMounted.current) setLoadError(toErrorMessage(error));
    } finally {
      if (isMounted.current) setHasLoaded(true);
    }
  }, []);

  const refresh = useCallback(() => {
    const next = requestChain.current.then(fetchStatuses);
    requestChain.current = next;
    return next;
  }, [fetchStatuses]);

  const manualRefresh = useCallback(async () => {
    setIsRefreshing(true);
    await refresh();
    if (isMounted.current) setIsRefreshing(false);
  }, [refresh]);

  // Poll every 3 seconds, scheduling the next poll only after the previous one finished.
  useEffect(() => {
    isMounted.current = true;
    let timer: number | undefined;
    let stopped = false;

    const poll = async () => {
      await refresh();
      if (!stopped) timer = window.setTimeout(poll, POLL_INTERVAL_MS);
    };
    const stopPolling = () => {
      stopped = true;
      window.clearTimeout(timer);
    };

    void poll();
    window.addEventListener("pagehide", stopPolling);
    return () => {
      stopPolling();
      isMounted.current = false;
      window.removeEventListener("pagehide", stopPolling);
    };
  }, [refresh]);

  const runAction = useCallback(
    async (name: string, status: EmulatorStatus, action: (name: string) => Promise<unknown>) => {
      setPendingStatus((current) => ({ ...current, [name]: status }));
      setActionErrors(({ [name]: _cleared, ...rest }) => rest);
      try {
        await action(name);
      } catch (error) {
        if (isMounted.current) {
          setActionErrors((current) => ({ ...current, [name]: toErrorMessage(error) }));
        }
      }
      await refresh();
      if (isMounted.current) {
        setPendingStatus(({ [name]: _done, ...rest }) => rest);
      }
    },
    [refresh],
  );

  const launch = useCallback((name: string) => runAction(name, "starting", launchEmulator), [runAction]);
  const stop = useCallback((name: string) => runAction(name, "stopping", stopEmulator), [runAction]);

  const visibleEmulators = emulators.map((emulator) => ({
    ...emulator,
    status: pendingStatus[emulator.name] ?? emulator.status,
    errorMessage: actionErrors[emulator.name] ?? emulator.errorMessage,
  }));

  return {
    emulators: visibleEmulators,
    loadError,
    hasLoaded,
    isRefreshing,
    refresh: manualRefresh,
    launch,
    stop,
  };
}
