import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { APP_VERSION, isTauriRuntime } from './adapters';
import {
  confirmDesktopCloseApp,
  getDesktopAppVersion,
  getDesktopCapabilities,
  listenDesktopCloseRequested,
  loadDesktopSettings,
  openExternalUrl,
  pickDesktopDirectory,
  pickDesktopFiles,
  readDesktopPreview,
  revealInFolder,
  saveDesktopSettings,
  setDesktopWindowTitle,
} from './adapters/tauriAdapter';
import {
  downloadAllAsZip,
  downloadBlob,
  getWebCapabilities,
  loadWebSettings,
  pickWebDirectory,
  saveWebSettings,
  scanWebFiles,
} from './adapters/webAdapter';
import { ActionBar } from './components/ActionBar';
import { AnimatedGuardModal } from './components/AnimatedGuardModal';
import { CompareModal } from './components/CompareModal';
import { CompressControlPanel } from './components/CompressControlPanel';
import { ConfirmRiskModal } from './components/ConfirmRiskModal';
import { HeaderBar } from './components/HeaderBar';
import { SettingsModal } from './components/SettingsModal';
import { TaskList } from './components/TaskList';
import { UpdateModal } from './components/UpdateModal';
import { useTaskBatch } from './hooks/useTaskBatch';
import { useUpdater } from './hooks/useUpdater';
import { getDict, I18nProvider, normalizeLanguage } from './i18n';
import type {
  AppSettings,
  CompressSettings,
  ImageTask,
  PlatformCapabilities,
  PreviewData,
} from './types';
import {
  DEFAULT_COMPRESS_SETTINGS,
  formatToMime,
  sanitizeLoadedCompressSettings,
} from './utils/format';

const RELEASES_URL = 'https://github.com/Jaaayden/zippix/releases';

const DEFAULT_APP_SETTINGS: AppSettings = {
  lang: 'en',
  theme: 'system',
  suffix: '-zippix',
  threads: 0,
  preserveExif: false,
  preserveIcc: true,
  autoCheckUpdate: true,
  autoDownloadUpdate: false,
  skippedVersion: null,
};

export default function App() {
  const isDesktop = useMemo(() => isTauriRuntime(), []);
  const [capabilities, setCapabilities] = useState<PlatformCapabilities>(() =>
    isDesktop
      ? {
          isDesktop: true,
          heicDecode: true,
          heicEncode: true,
          animatedWebp: false,
          cpuCount: navigator.hardwareConcurrency || 4,
          supportsDirectoryPicker: true,
        }
      : getWebCapabilities()
  );
  const [appSettings, setAppSettings] = useState<AppSettings>(() =>
    isDesktop ? DEFAULT_APP_SETTINGS : loadWebSettings()
  );
  const [compressSettings, setCompressSettings] = useState<CompressSettings>(() => {
    if (isDesktop) return { ...DEFAULT_COMPRESS_SETTINGS };
    const initial = loadWebSettings();
    const caps = getWebCapabilities();
    return sanitizeLoadedCompressSettings(
      initial.compressSettings,
      false,
      caps.heicEncode
    );
  });
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [appVersion, setAppVersion] = useState(APP_VERSION);
  const [settingsLoaded, setSettingsLoaded] = useState(!isDesktop);

  const [compareTask, setCompareTask] = useState<ImageTask | null>(null);
  const [previewData, setPreviewData] = useState<PreviewData | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [lastAppliedSettingsKey, setLastAppliedSettingsKey] = useState<string | null>(null);
  const [riskConfirmMode, setRiskConfirmMode] = useState<
    'close' | 'clearAll' | 'clearCompleted' | null
  >(null);
  const [closeRiskCount, setCloseRiskCount] = useState(0);

  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const webDirHandleRef = useRef<FileSystemDirectoryHandle | null>(null);
  const compressSettingsRef = useRef(compressSettings);
  const appSettingsRef = useRef(appSettings);
  const capabilitiesRef = useRef(capabilities);
  const persistCompressTimerRef = useRef<number | null>(null);
  const currentSettingsKeyRef = useRef('');

  const lang = normalizeLanguage(appSettings.lang);
  const dict = useMemo(() => getDict(lang), [lang]);

  const currentSettingsKey = useMemo(
    () =>
      JSON.stringify({
        compressSettings,
        suffix: appSettings.suffix,
        preserveExif: appSettings.preserveExif,
        preserveIcc: appSettings.preserveIcc,
      }),
    [compressSettings, appSettings.suffix, appSettings.preserveExif, appSettings.preserveIcc]
  );

  useEffect(() => {
    currentSettingsKeyRef.current = currentSettingsKey;
  }, [currentSettingsKey]);

  useEffect(() => {
    compressSettingsRef.current = compressSettings;
  }, [compressSettings]);
  useEffect(() => {
    appSettingsRef.current = appSettings;
  }, [appSettings]);
  useEffect(() => {
    capabilitiesRef.current = capabilities;
  }, [capabilities]);

  // Sync document lang, title & native desktop window title
  useEffect(() => {
    document.documentElement.lang = lang;
    document.title = dict.app.title;
    if (isDesktop) {
      void setDesktopWindowTitle(dict.app.title);
    }
  }, [isDesktop, lang, dict.app.title]);

  // Apply theme
  useEffect(() => {
    const apply = () => {
      const mode = appSettings.theme;
      const dark =
        mode === 'dark' ||
        (mode === 'system' &&
          window.matchMedia('(prefers-color-scheme: dark)').matches);
      document.documentElement.dataset.theme = dark ? 'dark' : 'light';
    };
    apply();
    if (appSettings.theme === 'system') {
      const mq = window.matchMedia('(prefers-color-scheme: dark)');
      mq.addEventListener('change', apply);
      return () => mq.removeEventListener('change', apply);
    }
  }, [appSettings.theme]);

  // Load desktop capabilities, version & persisted settings
  useEffect(() => {
    if (!isDesktop) return;
    let active = true;
    Promise.all([
      getDesktopCapabilities().catch(() => null),
      getDesktopAppVersion().catch(() => APP_VERSION),
      loadDesktopSettings().catch(() => DEFAULT_APP_SETTINGS),
    ])
      .then(([caps, ver, loaded]) => {
        if (!active) return;
        const resolvedCaps = caps ?? capabilitiesRef.current;
        if (caps) setCapabilities(caps);
        setAppVersion(ver);
        const normalized: AppSettings = {
          ...DEFAULT_APP_SETTINGS,
          ...loaded,
          lang: normalizeLanguage(loaded.lang),
          preserveIcc: loaded.preserveIcc ?? true,
        };
        setAppSettings(normalized);
        setCompressSettings(
          sanitizeLoadedCompressSettings(
            loaded.compressSettings,
            true,
            resolvedCaps.heicEncode
          )
        );
      })
      .finally(() => {
        if (active) setSettingsLoaded(true);
      });
    return () => {
      active = false;
    };
  }, [isDesktop]);

  useEffect(() => {
    return () => {
      if (persistCompressTimerRef.current !== null) {
        window.clearTimeout(persistCompressTimerRef.current);
      }
    };
  }, []);

  const persistSettings = useCallback(
    (next: AppSettings) => {
      if (isDesktop) {
        saveDesktopSettings(next).catch(() => {});
      } else {
        saveWebSettings(next);
      }
    },
    [isDesktop]
  );

  const handleUpdateAppSettings = useCallback(
    (next: AppSettings) => {
      const withCompress: AppSettings = {
        ...next,
        compressSettings: next.compressSettings ?? compressSettingsRef.current,
      };
      setAppSettings(withCompress);
      persistSettings(withCompress);
    },
    [persistSettings]
  );

  const handleCompressSettingsChange = useCallback(
    (updater: (prev: CompressSettings) => CompressSettings) => {
      setCompressSettings((prev) => {
        const next = updater(prev);
        if (persistCompressTimerRef.current !== null) {
          window.clearTimeout(persistCompressTimerRef.current);
        }
        persistCompressTimerRef.current = window.setTimeout(() => {
          const toSave: AppSettings = {
            ...appSettingsRef.current,
            compressSettings: next,
          };
          appSettingsRef.current = toSave;
          persistSettings(toSave);
        }, 300);
        return next;
      });
    },
    [persistSettings]
  );

  const handleOpenExternalUrl = useCallback(
    (url: string) => {
      if (isDesktop) {
        openExternalUrl(url).catch(() => {});
      } else {
        window.open(url, '_blank', 'noopener,noreferrer');
      }
    },
    [isDesktop]
  );

  const handleBatchStarted = useCallback(() => {
    setLastAppliedSettingsKey(currentSettingsKeyRef.current);
  }, []);

  const batch = useTaskBatch({
    isDesktop,
    compressSettingsRef,
    appSettingsRef,
    capabilitiesRef,
    webDirHandleRef,
    onBatchStarted: handleBatchStarted,
  });

  useEffect(() => {
    if (batch.counts.total === 0) {
      setLastAppliedSettingsKey(null);
    }
  }, [batch.counts.total]);

  // Listen for desktop window close / Cmd+Q when unresolved attention backups exist
  useEffect(() => {
    if (!isDesktop) return;
    let active = true;
    let unlisten: (() => void) | null = null;
    listenDesktopCloseRequested((count) => {
      if (!active) return;
      setCloseRiskCount(count);
      setRiskConfirmMode('close');
    }).then((fn) => {
      if (!active) {
        fn();
        return;
      }
      unlisten = fn;
    });
    return () => {
      active = false;
      unlisten?.();
    };
  }, [isDesktop]);

  const clearingCompletedRiskCount = useMemo(() => {
    if (!isDesktop) return 0;
    return batch.tasks.reduce(
      (acc, t) =>
        acc +
        ((t.status === 'done' || t.status === 'skipped') &&
        t.canRestore &&
        Boolean(t.note)
          ? 1
          : 0),
      0
    );
  }, [isDesktop, batch.tasks]);

  const handleRequestClearList = useCallback(() => {
    if (batch.isRestoring) return;
    if (isDesktop && batch.counts.unresolvedAttentionBackups > 0) {
      setRiskConfirmMode('clearAll');
      return;
    }
    batch.handleClearList();
  }, [
    isDesktop,
    batch.isRestoring,
    batch.counts.unresolvedAttentionBackups,
    batch.handleClearList,
  ]);

  const handleRequestClearCompleted = useCallback(() => {
    if (batch.isRestoring) return;
    if (isDesktop && clearingCompletedRiskCount > 0) {
      setRiskConfirmMode('clearCompleted');
      return;
    }
    batch.handleClearCompleted();
  }, [
    isDesktop,
    batch.isRestoring,
    clearingCompletedRiskCount,
    batch.handleClearCompleted,
  ]);

  const settingsChanged =
    batch.counts.total > 0 &&
    !batch.isRunning &&
    !batch.isRestoring &&
    lastAppliedSettingsKey !== null &&
    currentSettingsKey !== lastAppliedSettingsKey;

  const updater = useUpdater({
    isDesktop,
    settingsLoaded,
    autoCheckUpdate: appSettings.autoCheckUpdate,
    isRunningRef: batch.isRunningRef,
    appSettingsRef,
    onUpdateAppSettings: handleUpdateAppSettings,
    dict,
  });

  const handleAddFiles = useCallback(async () => {
    if (batch.isRestoring) return;
    if (isDesktop) {
      const paths = await pickDesktopFiles(dict.app.dialogImagesFilter);
      await batch.addDesktopPaths(paths);
    } else {
      fileInputRef.current?.click();
    }
  }, [isDesktop, batch.isRestoring, dict.app.dialogImagesFilter, batch.addDesktopPaths]);

  const handleAddFolder = useCallback(async () => {
    if (!isDesktop || batch.isRestoring) return;
    const dir = await pickDesktopDirectory();
    if (dir) await batch.addDesktopPaths([dir]);
  }, [isDesktop, batch.isRestoring, batch.addDesktopPaths]);

  const anyModalOpen =
    settingsOpen ||
    updater.updateModalOpen ||
    compareTask !== null ||
    batch.pendingAnimatedPrompt !== null ||
    riskConfirmMode !== null;

  // Global keyboard shortcuts (Cmd/Ctrl+O, Cmd/Ctrl+Shift+O, Cmd/Ctrl+,)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.altKey) return;
      const key = e.key.toLowerCase();
      if (key === ',') {
        if (anyModalOpen && !settingsOpen) return;
        e.preventDefault();
        setSettingsOpen(true);
        return;
      }
      if (anyModalOpen || batch.isRestoring) return;
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable)
      ) {
        return;
      }
      if (key === 'o' && e.shiftKey && isDesktop) {
        e.preventDefault();
        void handleAddFolder();
      } else if (key === 'o' && !e.shiftKey) {
        e.preventDefault();
        void handleAddFiles();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [
    isDesktop,
    anyModalOpen,
    batch.isRestoring,
    settingsOpen,
    handleAddFiles,
    handleAddFolder,
  ]);

  const handleWebInputChange = async (e: React.ChangeEvent<HTMLInputElement>) => {
    if (!e.target.files) return;
    const scanned = scanWebFiles(e.target.files);
    e.target.value = '';
    await batch.addWebFiles(scanned);
  };

  const handleRevealTask = useCallback((path: string) => {
    revealInFolder(path).catch(() => {});
  }, []);

  const handleDownloadTask = useCallback((task: ImageTask) => {
    if (task.outputBytes && task.outputFormat) {
      downloadBlob(task.outputBytes, task.outputName || task.name, task.outputFormat);
    }
  }, []);

  const handleOpenCompare = useCallback(
    async (task: ImageTask) => {
      setCompareTask(task);
      setPreviewLoading(true);
      setPreviewData((old) => {
        old?.cleanup();
        return null;
      });
      try {
        if (isDesktop && task.sourcePath && task.outputPath) {
          const data = await readDesktopPreview(task.sourcePath, task.outputPath);
          setPreviewData(data);
        } else if (task.file && task.outputBytes && task.outputFormat) {
          const origUrl = URL.createObjectURL(task.file);
          const copy = new Uint8Array(task.outputBytes.byteLength);
          copy.set(task.outputBytes);
          const outBlob = new Blob([copy], { type: formatToMime(task.outputFormat) });
          const compUrl = URL.createObjectURL(outBlob);
          setPreviewData({
            originalUrl: origUrl,
            compressedUrl: compUrl,
            cleanup: () => {
              URL.revokeObjectURL(origUrl);
              URL.revokeObjectURL(compUrl);
            },
          });
        }
      } finally {
        setPreviewLoading(false);
      }
    },
    [isDesktop]
  );

  const handleCloseCompare = useCallback(() => {
    setPreviewData((old) => {
      old?.cleanup();
      return null;
    });
    setCompareTask(null);
  }, []);

  const handleChooseCustomDir = async () => {
    if (isDesktop) {
      const dir = await pickDesktopDirectory();
      if (dir) {
        handleCompressSettingsChange((s) => ({
          ...s,
          saveMode: 'customDir',
          customDir: dir,
        }));
      }
    } else {
      const handle = await pickWebDirectory();
      if (handle) {
        webDirHandleRef.current = handle;
        handleCompressSettingsChange((s) => ({
          ...s,
          webSaveMode: 'directory',
          customDir: handle.name,
        }));
      }
    }
  };

  return (
    <I18nProvider lang={lang}>
      <div
        className="flex h-full flex-col select-none"
        style={{ background: 'var(--bg-app)', color: 'var(--text-primary)' }}
        onDragOver={batch.handleWebDragOver}
        onDragLeave={batch.handleWebDragLeave}
        onDrop={batch.handleWebDrop}
      >
        <input
          ref={fileInputRef}
          type="file"
          multiple
          accept=".jpg,.jpeg,.png,.gif,.svg,.webp,.avif,.heic,.heif,image/*"
          className="hidden"
          onChange={handleWebInputChange}
        />

        <HeaderBar
          isDesktop={isDesktop}
          appVersion={appVersion}
          updateState={updater.updateState}
          onOpenUpdateModal={() => updater.setUpdateModalOpen(true)}
          onOpenSettings={() => setSettingsOpen(true)}
        />

        <TaskList
          tasks={batch.tasks}
          filteredTasks={batch.filteredTasks}
          filter={batch.filter}
          onFilterChange={batch.setFilter}
          counts={batch.counts}
          isDesktop={isDesktop}
          isDragging={batch.isDragging}
          isScanning={batch.isScanning}
          isRunning={batch.isRunning}
          isRestoring={batch.isRestoring}
          modalOpen={anyModalOpen}
          selectionMode={batch.selectionMode}
          selectedIds={batch.selectedIds}
          onToggleSelectionMode={batch.toggleSelectionMode}
          onExitSelectionMode={batch.exitSelectionMode}
          onToggleSelectTask={batch.toggleSelectTask}
          onToggleSelectAllFiltered={batch.toggleSelectAllFiltered}
          onSelectAllFiltered={batch.selectAllFiltered}
          onClearSelection={batch.clearSelection}
          onRestoreSelected={batch.handleRestoreSelected}
          onRecompressSelected={batch.handleRecompressSelected}
          onRemoveSelected={batch.handleRemoveSelected}
          onEmptyClick={handleAddFiles}
          onCompare={handleOpenCompare}
          onReveal={handleRevealTask}
          onDownload={handleDownloadTask}
          onRecompress={batch.handleRecompressOne}
          onRestore={batch.handleRestoreOne}
          onRetryFailed={batch.handleRetryFailed}
          onRemove={batch.handleRemoveTask}
        />

        <ActionBar
          isDesktop={isDesktop}
          isRunning={batch.isRunning}
          isRestoring={batch.isRestoring}
          taskCount={batch.counts.total}
          completedCount={batch.counts.completed}
          settingsChanged={settingsChanged}
          onAddFiles={handleAddFiles}
          onAddFolder={handleAddFolder}
          onDownloadZip={() => {
            void downloadAllAsZip(batch.tasks);
          }}
          onClearCompleted={handleRequestClearCompleted}
          onClearList={handleRequestClearList}
          onStop={batch.handleStop}
          onRecompressAll={batch.handleRecompressAll}
        />

        <CompressControlPanel
          isDesktop={isDesktop}
          capabilities={capabilities}
          compressSettings={compressSettings}
          onCompressSettingsChange={handleCompressSettingsChange}
          suffix={appSettings.suffix}
          onSuffixChange={(nextSuffix) =>
            handleUpdateAppSettings({ ...appSettingsRef.current, suffix: nextSuffix })
          }
          onChooseCustomDir={() => {
            void handleChooseCustomDir();
          }}
        />

        <SettingsModal
          open={settingsOpen}
          onClose={() => setSettingsOpen(false)}
          settings={appSettings}
          onChange={handleUpdateAppSettings}
          capabilities={capabilities}
          appVersion={appVersion}
          isDesktop={isDesktop}
          updateState={updater.updateState}
          onCheckUpdate={() => {
            void updater.checkForUpdates({ silent: false });
          }}
          onOpenUpdateModal={() => {
            setSettingsOpen(false);
            updater.setUpdateModalOpen(true);
          }}
          onOpenExternalUrl={handleOpenExternalUrl}
        />

        <UpdateModal
          open={updater.updateModalOpen}
          onClose={() => updater.setUpdateModalOpen(false)}
          appVersion={appVersion}
          updateState={updater.updateState}
          isRunning={batch.isRunning}
          onInstallNow={() => {
            void updater.handleInstallUpdate();
          }}
          onSkipVersion={updater.handleSkipVersion}
          onOpenReleases={() => handleOpenExternalUrl(RELEASES_URL)}
        />

        <CompareModal
          task={compareTask}
          preview={previewData}
          loading={previewLoading}
          isDesktop={isDesktop}
          isRunning={batch.isRunning}
          isRestoring={batch.isRestoring}
          onRestore={batch.handleRestoreOne}
          onClose={handleCloseCompare}
        />

        <AnimatedGuardModal
          open={batch.pendingAnimatedPrompt !== null}
          animatedTasks={batch.pendingAnimatedPrompt?.animatedTasks ?? []}
          isOverwrite={isDesktop && compressSettings.saveMode === 'overwrite'}
          onChoose={batch.resolveAnimatedPrompt}
        />

        <ConfirmRiskModal
          mode={riskConfirmMode}
          count={
            riskConfirmMode === 'close'
              ? Math.max(closeRiskCount, batch.counts.unresolvedAttentionBackups)
              : riskConfirmMode === 'clearCompleted'
                ? clearingCompletedRiskCount
                : batch.counts.unresolvedAttentionBackups
          }
          onReviewAttention={() => {
            setRiskConfirmMode(null);
            setSettingsOpen(false);
            handleCloseCompare();
            batch.setFilter('attention');
          }}
          onConfirmAnyway={() => {
            const m = riskConfirmMode;
            setRiskConfirmMode(null);
            if (m === 'close') {
              void confirmDesktopCloseApp();
            } else if (m === 'clearCompleted') {
              batch.handleClearCompleted();
            } else {
              batch.handleClearList();
            }
          }}
          onCancel={() => setRiskConfirmMode(null)}
        />

        <span className="sr-only">Zippix {appVersion}</span>
      </div>
    </I18nProvider>
  );
}
