import { useCallback, useEffect, useRef, useState } from 'react';
import {
  checkDesktopUpdate,
  type DesktopUpdateHandle,
  relaunchDesktopApp,
} from '../adapters/tauriAdapter';
import { formatUpdateError, type TranslationDict } from '../i18n';
import type { AppSettings, UpdateState } from '../types';

const INITIAL_UPDATE_STATE: UpdateState = {
  status: 'idle',
  info: null,
  progress: null,
  error: null,
  lastCheckedAt: null,
};

interface UseUpdaterParams {
  isDesktop: boolean;
  settingsLoaded: boolean;
  autoCheckUpdate: boolean;
  isRunningRef: React.MutableRefObject<boolean>;
  appSettingsRef: React.MutableRefObject<AppSettings>;
  onUpdateAppSettings: (next: AppSettings) => void;
  dict: TranslationDict;
}

export function useUpdater({
  isDesktop,
  settingsLoaded,
  autoCheckUpdate,
  isRunningRef,
  appSettingsRef,
  onUpdateAppSettings,
  dict,
}: UseUpdaterParams) {
  const [updateState, setUpdateState] = useState<UpdateState>(INITIAL_UPDATE_STATE);
  const [updateModalOpen, setUpdateModalOpen] = useState(false);

  const updateHandleRef = useRef<DesktopUpdateHandle | null>(null);
  const updateStatusRef = useRef(updateState.status);
  const startupCheckDoneRef = useRef(false);
  const dictRef = useRef(dict);

  useEffect(() => {
    updateStatusRef.current = updateState.status;
  }, [updateState.status]);

  useEffect(() => {
    dictRef.current = dict;
  }, [dict]);

  useEffect(() => {
    return () => {
      updateHandleRef.current?.close().catch(() => {});
      updateHandleRef.current = null;
    };
  }, []);

  const checkForUpdates = useCallback(
    async ({ silent }: { silent: boolean }) => {
      if (!isDesktop) return;
      if (
        updateStatusRef.current === 'checking' ||
        updateStatusRef.current === 'downloading' ||
        updateStatusRef.current === 'installing'
      ) {
        return;
      }

      setUpdateState((prev) => ({
        ...prev,
        status: 'checking',
        error: null,
      }));

      try {
        const handle = await checkDesktopUpdate();
        if (!handle) {
          if (updateHandleRef.current) {
            updateHandleRef.current.close().catch(() => {});
            updateHandleRef.current = null;
          }
          setUpdateState({
            status: 'up-to-date',
            info: null,
            progress: null,
            error: null,
            lastCheckedAt: Date.now(),
          });
          return;
        }

        if (updateHandleRef.current) {
          updateHandleRef.current.close().catch(() => {});
        }
        updateHandleRef.current = handle;

        const skipped = appSettingsRef.current.skippedVersion;
        if (silent && skipped && handle.info.version === skipped) {
          setUpdateState({
            status: 'idle',
            info: null,
            progress: null,
            error: null,
            lastCheckedAt: Date.now(),
          });
          handle.close().catch(() => {});
          updateHandleRef.current = null;
          return;
        }

        if (silent && appSettingsRef.current.autoDownloadUpdate) {
          setUpdateState({
            status: 'downloading',
            info: handle.info,
            progress: { downloaded: 0, total: null, percent: null },
            error: null,
            lastCheckedAt: Date.now(),
          });
          try {
            await handle.download((progress) => {
              setUpdateState((prev) => ({
                ...prev,
                status: 'downloading',
                progress,
              }));
            });
            setUpdateState((prev) => ({
              ...prev,
              status: 'ready',
              progress: {
                downloaded: prev.progress?.total ?? prev.progress?.downloaded ?? 0,
                total: prev.progress?.total ?? prev.progress?.downloaded ?? 0,
                percent: 100,
              },
            }));
            if (!isRunningRef.current) {
              setUpdateModalOpen(true);
            }
          } catch (dlErr) {
            setUpdateState((prev) => ({
              ...prev,
              status: 'available',
              progress: null,
              error: formatUpdateError(dlErr, dictRef.current),
            }));
          }
          return;
        }

        setUpdateState({
          status: 'available',
          info: handle.info,
          progress: null,
          error: null,
          lastCheckedAt: Date.now(),
        });
        if (!silent || !isRunningRef.current) {
          setUpdateModalOpen(true);
        }
      } catch (err) {
        if (silent) {
          setUpdateState((prev) => ({
            ...prev,
            status: 'idle',
            error: null,
            lastCheckedAt: Date.now(),
          }));
        } else {
          setUpdateState((prev) => ({
            ...prev,
            status: 'error',
            error: formatUpdateError(err, dictRef.current),
            lastCheckedAt: Date.now(),
          }));
        }
      }
    },
    [isDesktop, appSettingsRef, isRunningRef]
  );

  // Silent startup update check (desktop only, once after persisted settings load)
  useEffect(() => {
    if (!isDesktop || !settingsLoaded || startupCheckDoneRef.current) return;
    startupCheckDoneRef.current = true;
    if (!autoCheckUpdate) return;
    const timer = window.setTimeout(() => {
      checkForUpdates({ silent: true });
    }, 2500);
    return () => window.clearTimeout(timer);
  }, [isDesktop, settingsLoaded, autoCheckUpdate, checkForUpdates]);

  const handleInstallUpdate = useCallback(async () => {
    const handle = updateHandleRef.current;
    if (!handle) {
      checkForUpdates({ silent: false });
      return;
    }

    try {
      if (updateStatusRef.current === 'ready') {
        setUpdateState((prev) => ({ ...prev, status: 'installing', error: null }));
        await handle.install();
        await relaunchDesktopApp();
      } else {
        setUpdateState((prev) => ({
          ...prev,
          status: 'downloading',
          progress: { downloaded: 0, total: null, percent: null },
          error: null,
        }));
        await handle.downloadAndInstall((progress) => {
          setUpdateState((prev) => ({
            ...prev,
            status: 'downloading',
            progress,
          }));
        });
        setUpdateState((prev) => ({ ...prev, status: 'installing', error: null }));
        await relaunchDesktopApp();
      }
    } catch (err) {
      setUpdateState((prev) => ({
        ...prev,
        status: 'error',
        error: formatUpdateError(err, dictRef.current),
      }));
    }
  }, [checkForUpdates]);

  const handleSkipVersion = useCallback(
    (version: string) => {
      onUpdateAppSettings({
        ...appSettingsRef.current,
        skippedVersion: version,
      });
      setUpdateModalOpen(false);
    },
    [onUpdateAppSettings, appSettingsRef]
  );

  return {
    updateState,
    updateModalOpen,
    setUpdateModalOpen,
    checkForUpdates,
    handleInstallUpdate,
    handleSkipVersion,
  };
}
