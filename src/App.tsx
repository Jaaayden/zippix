import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  AlertTriangle,
  Archive,
  ExternalLink,
  FastForward,
  FolderOpen,
  FolderPlus,
  HardDrive,
  Image as ImageIcon,
  ImagePlus,
  Loader2,
  MoveHorizontal,
  MoveVertical,
  RefreshCw,
  Settings,
  Sparkles,
  Square,
  Trash2,
} from 'lucide-react';
import { APP_VERSION, isTauriRuntime } from './adapters';
import {
  cancelDesktopBatch,
  checkDesktopUpdate,
  clearDesktopSessionBackups,
  type DesktopUpdateHandle,
  getDesktopAppVersion,
  getDesktopCapabilities,
  listenDesktopDragDrop,
  loadDesktopSettings,
  openExternalUrl,
  pickDesktopDirectory,
  pickDesktopFiles,
  readDesktopPreview,
  readDesktopThumbnail,
  relaunchDesktopApp,
  revealInFolder,
  saveDesktopSettings,
  scanDesktopPaths,
  startDesktopBatch,
} from './adapters/tauriAdapter';
import {
  downloadAllAsZip,
  downloadBlob,
  getWebCapabilities,
  loadWebSettings,
  pickWebDirectory,
  saveWebSettings,
  scanWebDrop,
  scanWebFiles,
  webWorkerPool,
  writeFileToDirectory,
} from './adapters/webAdapter';
import { CompareModal } from './components/CompareModal';
import { SettingsModal } from './components/SettingsModal';
import { TaskRow } from './components/TaskRow';
import { UpdateModal } from './components/UpdateModal';
import type {
  AppSettings,
  CompressSettings,
  ImageTask,
  PlatformCapabilities,
  PreviewData,
  TargetFormat,
  UpdateState,
} from './types';
import {
  buildOutputFileName,
  formatBytes,
  formatRatio,
  formatToMime,
  toEngineOptions,
} from './utils/format';

const DEFAULT_COMPRESS_SETTINGS: CompressSettings = {
  width: '',
  height: '',
  keepAspectRatio: true,
  resizeMode: 'stretch',
  compressionKind: 'strength',
  strength: 2,
  targetSizeValue: 200,
  targetSizeUnit: 'KB',
  targetFormat: 'original',
  saveMode: 'originalDir',
  customDir: '',
  webSaveMode: 'download',
};

const TARGET_FORMATS: Array<{ value: TargetFormat; label: string }> = [
  { value: 'original', label: '原格式' },
  { value: 'webp', label: 'WebP' },
  { value: 'avif', label: 'AVIF' },
  { value: 'png', label: 'PNG' },
  { value: 'jpeg', label: 'JPG' },
  { value: 'heic', label: 'HEIC' },
];

const DEFAULT_APP_SETTINGS: AppSettings = {
  theme: 'system',
  suffix: '-zippix',
  threads: 0,
  preserveExif: false,
  autoCheckUpdate: true,
  autoDownloadUpdate: false,
  skippedVersion: null,
};

const INITIAL_UPDATE_STATE: UpdateState = {
  status: 'idle',
  info: null,
  progress: null,
  error: null,
  lastCheckedAt: null,
};

const RELEASES_URL = 'https://github.com/Jaaayden/zippix/releases';

function formatUpdateError(err: unknown): string {
  const raw = err instanceof Error ? err.message : String(err);
  const lower = raw.toLowerCase();
  if (lower.includes('404') || lower.includes('not found') || lower.includes('latest.json')) {
    return '未找到可用更新清单（可能尚未发布正式版本）';
  }
  if (
    lower.includes('network') ||
    lower.includes('dns') ||
    lower.includes('timeout') ||
    lower.includes('error sending request') ||
    lower.includes('connect') ||
    lower.includes('fetch')
  ) {
    return '网络连接失败，请检查网络或代理设置后重试';
  }
  return raw.length > 160 ? `${raw.slice(0, 160)}…` : raw;
}

let idSeq = 1;
function nextTaskId(): string {
  return `task-${Date.now()}-${idSeq++}`;
}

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
  const [compressSettings, setCompressSettings] = useState<CompressSettings>(
    DEFAULT_COMPRESS_SETTINGS
  );
  const [tasks, setTasks] = useState<ImageTask[]>([]);
  const [isDragging, setIsDragging] = useState(false);
  const [isScanning, setIsScanning] = useState(false);
  const [isRunning, setIsRunning] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [sliderHover, setSliderHover] = useState(false);
  const [appVersion, setAppVersion] = useState(APP_VERSION);
  const [settingsLoaded, setSettingsLoaded] = useState(!isDesktop);
  const [updateState, setUpdateState] = useState<UpdateState>(INITIAL_UPDATE_STATE);
  const [updateModalOpen, setUpdateModalOpen] = useState(false);

  const [compareTask, setCompareTask] = useState<ImageTask | null>(null);
  const [previewData, setPreviewData] = useState<PreviewData | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);

  const activeBatchIdRef = useRef<string | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const webDirHandleRef = useRef<FileSystemDirectoryHandle | null>(null);
  const compressSettingsRef = useRef(compressSettings);
  const appSettingsRef = useRef(appSettings);
  const capabilitiesRef = useRef(capabilities);
  const isRunningRef = useRef(isRunning);
  const updateHandleRef = useRef<DesktopUpdateHandle | null>(null);
  const updateStatusRef = useRef(updateState.status);
  const startupCheckDoneRef = useRef(false);
  const runBatchRef = useRef<(list: ImageTask[]) => Promise<void>>(async () => {});
  const sessionGenRef = useRef(0);
  const pendingUpdatesRef = useRef<Map<string, Partial<ImageTask>>>(new Map());
  const flushTimerRef = useRef<number | null>(null);
  const pendingThumbsRef = useRef<Map<string, string>>(new Map());
  const thumbTimerRef = useRef<number | null>(null);

  const flushPendingUpdates = useCallback(() => {
    if (flushTimerRef.current !== null) {
      window.clearTimeout(flushTimerRef.current);
      flushTimerRef.current = null;
    }
    if (pendingUpdatesRef.current.size === 0) return;
    const batch = new Map(pendingUpdatesRef.current);
    pendingUpdatesRef.current.clear();
    setTasks((prev) =>
      prev.map((t) => {
        const patch = batch.get(t.id);
        return patch ? { ...t, ...patch } : t;
      })
    );
  }, []);

  const queueTaskUpdate = useCallback(
    (id: string, patch: Partial<ImageTask>) => {
      const existing = pendingUpdatesRef.current.get(id);
      pendingUpdatesRef.current.set(id, existing ? { ...existing, ...patch } : patch);
      if (flushTimerRef.current === null) {
        flushTimerRef.current = window.setTimeout(flushPendingUpdates, 50);
      }
    },
    [flushPendingUpdates]
  );

  const flushPendingThumbs = useCallback(() => {
    if (thumbTimerRef.current !== null) {
      window.clearTimeout(thumbTimerRef.current);
      thumbTimerRef.current = null;
    }
    if (pendingThumbsRef.current.size === 0) return;
    const batch = new Map(pendingThumbsRef.current);
    pendingThumbsRef.current.clear();
    setTasks((prev) =>
      prev.map((t) => {
        const url = batch.get(t.id);
        return url ? { ...t, thumbnailUrl: url } : t;
      })
    );
  }, []);

  const queueThumbnailUpdate = useCallback(
    (id: string, url: string) => {
      pendingThumbsRef.current.set(id, url);
      if (thumbTimerRef.current === null) {
        thumbTimerRef.current = window.setTimeout(flushPendingThumbs, 120);
      }
    },
    [flushPendingThumbs]
  );

  useEffect(() => {
    return () => {
      if (flushTimerRef.current !== null) window.clearTimeout(flushTimerRef.current);
      if (thumbTimerRef.current !== null) window.clearTimeout(thumbTimerRef.current);
    };
  }, []);

  useEffect(() => {
    compressSettingsRef.current = compressSettings;
  }, [compressSettings]);
  useEffect(() => {
    appSettingsRef.current = appSettings;
  }, [appSettings]);
  useEffect(() => {
    capabilitiesRef.current = capabilities;
  }, [capabilities]);
  useEffect(() => {
    isRunningRef.current = isRunning;
  }, [isRunning]);
  useEffect(() => {
    updateStatusRef.current = updateState.status;
  }, [updateState.status]);
  useEffect(() => {
    return () => {
      updateHandleRef.current?.close().catch(() => {});
      updateHandleRef.current = null;
    };
  }, []);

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
    getDesktopCapabilities().then(setCapabilities).catch(() => {});
    getDesktopAppVersion().then(setAppVersion).catch(() => {});
    loadDesktopSettings()
      .then((loaded) => {
        setAppSettings(loaded);
      })
      .catch(() => {})
      .finally(() => {
        setSettingsLoaded(true);
      });
  }, [isDesktop]);

  const handleUpdateAppSettings = useCallback(
    (next: AppSettings) => {
      setAppSettings(next);
      if (isDesktop) {
        saveDesktopSettings(next).catch(() => {});
      } else {
        saveWebSettings(next);
      }
    },
    [isDesktop]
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
              error: formatUpdateError(dlErr),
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
            error: formatUpdateError(err),
            lastCheckedAt: Date.now(),
          }));
        }
      }
    },
    [isDesktop]
  );

  // Silent startup update check (desktop only, once after persisted settings load)
  useEffect(() => {
    if (!isDesktop || !settingsLoaded || startupCheckDoneRef.current) return;
    startupCheckDoneRef.current = true;
    if (!appSettings.autoCheckUpdate) return;
    const timer = window.setTimeout(() => {
      checkForUpdates({ silent: true });
    }, 2500);
    return () => window.clearTimeout(timer);
  }, [isDesktop, settingsLoaded, appSettings.autoCheckUpdate, checkForUpdates]);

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
        error: formatUpdateError(err),
      }));
    }
  }, [checkForUpdates]);

  const handleSkipVersion = useCallback(
    (version: string) => {
      handleUpdateAppSettings({
        ...appSettingsRef.current,
        skippedVersion: version,
      });
      setUpdateModalOpen(false);
    },
    [handleUpdateAppSettings]
  );

  // Batch runner
  const runBatch = useCallback(
    async (targetTasks: ImageTask[]) => {
      if (targetTasks.length === 0) return;
      const cs = compressSettingsRef.current;
      const as = appSettingsRef.current;
      const caps = capabilitiesRef.current;

      const engineOpts = toEngineOptions(cs, as.preserveExif);
      const batchId = `batch-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
      activeBatchIdRef.current = batchId;
      setIsRunning(true);

      const ids = new Set(targetTasks.map((t) => t.id));
      setTasks((prev) =>
        prev.map((t) =>
          ids.has(t.id)
            ? {
                ...t,
                status: 'pending',
                error: undefined,
                note: undefined,
                outputSize: undefined,
                outputFormat: undefined,
                outputPath: undefined,
                outputBytes: undefined,
                outputName: undefined,
                elapsedMs: undefined,
              }
            : t
        )
      );

      if (isDesktop) {
        try {
          await startDesktopBatch(
            batchId,
            targetTasks,
            engineOpts,
            {
              mode: cs.saveMode,
              customDir: cs.saveMode === 'customDir' && cs.customDir ? cs.customDir : null,
              suffix: as.suffix,
            },
            as.threads,
            (ev) => {
              if (ev.event === 'started') {
                queueTaskUpdate(ev.data.id, { status: 'processing' });
              } else if (ev.event === 'completed') {
                const d = ev.data;
                queueTaskUpdate(d.id, {
                  status: d.skippedNoSavings ? 'skipped' : 'done',
                  outputPath: d.outputPath,
                  outputName: d.outputName,
                  outputSize: d.outputSize,
                  outputFormat: d.outputFormat,
                  originalWidth: d.originalWidth,
                  originalHeight: d.originalHeight,
                  outputWidth: d.outputWidth,
                  outputHeight: d.outputHeight,
                  elapsedMs: d.elapsedMs,
                  note: d.note ?? undefined,
                });
              } else if (ev.event === 'failed') {
                queueTaskUpdate(ev.data.id, { status: 'error', error: ev.data.error });
              } else if (ev.event === 'cancelled') {
                queueTaskUpdate(ev.data.id, { status: 'cancelled' });
              } else if (ev.event === 'finished') {
                flushPendingUpdates();
              }
            }
          );
        } finally {
          flushPendingUpdates();
          if (activeBatchIdRef.current === batchId) {
            activeBatchIdRef.current = null;
            setIsRunning(false);
          }
        }
      } else {
        const workerCount =
          as.threads > 0 ? as.threads : Math.max(1, Math.min(caps.cpuCount, 6));
        try {
          await webWorkerPool.run(
            targetTasks,
            engineOpts,
            as.suffix,
            workerCount,
            {
              onStarted: (id) => {
                queueTaskUpdate(id, { status: 'processing' });
              },
              onCompleted: (id, payload) => {
                if (
                  cs.webSaveMode === 'directory' &&
                  webDirHandleRef.current &&
                  payload.outputBytes
                ) {
                  writeFileToDirectory(
                    webDirHandleRef.current,
                    payload.outputName,
                    payload.outputBytes
                  ).catch(() => {});
                }
                queueTaskUpdate(id, {
                  status: payload.skippedNoSavings ? 'skipped' : 'done',
                  outputBytes: payload.outputBytes,
                  outputName: payload.outputName,
                  outputFormat: payload.outputFormat,
                  outputSize: payload.outputSize,
                  originalWidth: payload.originalWidth,
                  originalHeight: payload.originalHeight,
                  outputWidth: payload.outputWidth,
                  outputHeight: payload.outputHeight,
                  elapsedMs: payload.elapsedMs,
                  note: payload.note ?? undefined,
                });
              },
              onFailed: (id, error) => {
                queueTaskUpdate(id, { status: 'error', error });
              },
              onCancelled: (id) => {
                queueTaskUpdate(id, { status: 'cancelled' });
              },
            }
          );
        } finally {
          flushPendingUpdates();
          if (activeBatchIdRef.current === batchId) {
            activeBatchIdRef.current = null;
            setIsRunning(false);
          }
        }
      }
    },
    [isDesktop, queueTaskUpdate, flushPendingUpdates]
  );

  useEffect(() => {
    runBatchRef.current = runBatch;
  }, [runBatch]);

  const loadDesktopThumbnailsThrottled = useCallback(
    (targets: ImageTask[], gen: number) => {
      const slice = targets.filter((t) => Boolean(t.sourcePath)).slice(0, 40);
      if (slice.length === 0) return;
      let cursor = 0;
      const concurrency = 2;

      const worker = async () => {
        while (cursor < slice.length) {
          if (sessionGenRef.current !== gen) return;
          const task = slice[cursor++];
          if (!task?.sourcePath) continue;
          const url = await readDesktopThumbnail(task.sourcePath);
          if (sessionGenRef.current !== gen) return;
          if (url) queueThumbnailUpdate(task.id, url);
        }
      };

      const runners = Array.from({ length: Math.min(concurrency, slice.length) }, () => worker());
      Promise.all(runners).finally(() => {
        if (sessionGenRef.current === gen) {
          flushPendingThumbs();
        }
      });
    },
    [queueThumbnailUpdate, flushPendingThumbs]
  );

  const addDesktopPaths = useCallback(
    async (paths: string[]) => {
      if (paths.length === 0) return;
      const gen = sessionGenRef.current;
      setIsScanning(true);
      let scanned;
      try {
        scanned = await scanDesktopPaths(paths);
      } finally {
        setIsScanning(false);
      }
      if (sessionGenRef.current !== gen || scanned.length === 0) return;

      const newTasks: ImageTask[] = scanned.map((f) => ({
        id: nextTaskId(),
        name: f.name,
        sourcePath: f.path,
        relativePath: f.relativePath ?? undefined,
        originalSize: f.size,
        inputFormat: f.format,
        status: 'pending',
      }));

      setTasks((prev) => [...prev, ...newTasks]);

      // Start compression immediately; load lightweight thumbnails on a 2-slot background queue
      const batchPromise = runBatchRef.current(newTasks);
      loadDesktopThumbnailsThrottled(newTasks, gen);
      await batchPromise;
    },
    [loadDesktopThumbnailsThrottled]
  );

  const addWebFiles = useCallback(
    async (scanned: Array<{ file: File; relativePath?: string; format: ImageTask['inputFormat'] }>) => {
      if (scanned.length === 0) return;
      const newTasks: ImageTask[] = scanned.map(({ file, relativePath, format }) => {
        const canPreview = !['heic'].includes(format);
        const thumbnailUrl = canPreview ? URL.createObjectURL(file) : undefined;
        return {
          id: nextTaskId(),
          name: file.name,
          file,
          relativePath,
          originalSize: file.size,
          inputFormat: format,
          status: 'pending',
          thumbnailUrl,
        };
      });
      setTasks((prev) => [...prev, ...newTasks]);
      await runBatchRef.current(newTasks);
    },
    []
  );

  // Native Tauri drag & drop listener
  useEffect(() => {
    if (!isDesktop) return;
    let unlisten: (() => void) | null = null;
    listenDesktopDragDrop({
      onEnter: () => setIsDragging(true),
      onLeave: () => setIsDragging(false),
      onDrop: (paths) => {
        addDesktopPaths(paths);
      },
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, [isDesktop, addDesktopPaths]);

  // Clipboard paste support (web & desktop)
  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      const files = Array.from(e.clipboardData?.files ?? []);
      if (files.length === 0 || isDesktop) return;
      const scanned = scanWebFiles(files);
      if (scanned.length > 0) {
        addWebFiles(scanned);
      }
    };
    window.addEventListener('paste', onPaste);
    return () => window.removeEventListener('paste', onPaste);
  }, [isDesktop, addWebFiles]);

  // HTML5 drag & drop for web
  const handleWebDragOver = (e: React.DragEvent) => {
    if (isDesktop) return;
    e.preventDefault();
    setIsDragging(true);
  };
  const handleWebDragLeave = (e: React.DragEvent) => {
    if (isDesktop) return;
    if (e.currentTarget === e.target) setIsDragging(false);
  };
  const handleWebDrop = async (e: React.DragEvent) => {
    if (isDesktop) return;
    e.preventDefault();
    setIsDragging(false);
    const scanned = await scanWebDrop(e.dataTransfer);
    await addWebFiles(scanned);
  };

  const handleAddFiles = async () => {
    if (isDesktop) {
      const paths = await pickDesktopFiles();
      await addDesktopPaths(paths);
    } else {
      fileInputRef.current?.click();
    }
  };

  const handleAddFolder = async () => {
    if (!isDesktop) return;
    const dir = await pickDesktopDirectory();
    if (dir) await addDesktopPaths([dir]);
  };

  const handleWebInputChange = async (e: React.ChangeEvent<HTMLInputElement>) => {
    if (!e.target.files) return;
    const scanned = scanWebFiles(e.target.files);
    e.target.value = '';
    await addWebFiles(scanned);
  };

  const handleClearList = () => {
    sessionGenRef.current += 1;
    pendingUpdatesRef.current.clear();
    pendingThumbsRef.current.clear();
    if (flushTimerRef.current !== null) {
      window.clearTimeout(flushTimerRef.current);
      flushTimerRef.current = null;
    }
    if (thumbTimerRef.current !== null) {
      window.clearTimeout(thumbTimerRef.current);
      thumbTimerRef.current = null;
    }
    if (isRunning) {
      handleStop();
    }
    if (!isDesktop) {
      for (const t of tasks) {
        if (t.thumbnailUrl?.startsWith('blob:')) URL.revokeObjectURL(t.thumbnailUrl);
      }
    } else {
      clearDesktopSessionBackups().catch(() => {});
    }
    setTasks([]);
  };

  const handleStop = () => {
    const id = activeBatchIdRef.current;
    if (!id) return;
    if (isDesktop) {
      cancelDesktopBatch(id).catch(() => {});
    } else {
      webWorkerPool.cancel();
      activeBatchIdRef.current = null;
      setIsRunning(false);
      flushPendingUpdates();
      setTasks((prev) =>
        prev.map((t) =>
          t.status === 'pending' || t.status === 'processing'
            ? { ...t, status: 'cancelled' }
            : t
        )
      );
    }
  };

  const handleRecompressAll = () => {
    if (tasks.length === 0) return;
    runBatch(tasks);
  };

  const handleRecompressOne = useCallback(
    (task: ImageTask) => {
      runBatch([task]);
    },
    [runBatch]
  );

  const handleRemoveTask = useCallback((id: string) => {
    setTasks((prev) => {
      const target = prev.find((t) => t.id === id);
      if (target?.thumbnailUrl?.startsWith('blob:')) {
        URL.revokeObjectURL(target.thumbnailUrl);
      }
      return prev.filter((t) => t.id !== id);
    });
  }, []);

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

  const handleCloseCompare = () => {
    previewData?.cleanup();
    setPreviewData(null);
    setCompareTask(null);
  };

  const handleChooseCustomDir = async () => {
    if (isDesktop) {
      const dir = await pickDesktopDirectory();
      if (dir) {
        setCompressSettings((s) => ({ ...s, saveMode: 'customDir', customDir: dir }));
      }
    } else {
      const handle = await pickWebDirectory();
      if (handle) {
        webDirHandleRef.current = handle;
        setCompressSettings((s) => ({
          ...s,
          webSaveMode: 'directory',
          customDir: handle.name,
        }));
      }
    }
  };

  const summary = useMemo(() => {
    const done = tasks.filter((t) => t.status === 'done' || t.status === 'skipped');
    const totalIn = done.reduce((acc, t) => acc + t.originalSize, 0);
    const totalOut = done.reduce((acc, t) => acc + (t.outputSize ?? t.originalSize), 0);
    return {
      total: tasks.length,
      doneCount: done.length,
      totalIn,
      totalOut,
      savedBytes: Math.max(0, totalIn - totalOut),
    };
  }, [tasks]);

  const sliderPercent = (compressSettings.strength / 10) * 100;

  return (
    <div
      className="flex h-full flex-col select-none"
      style={{ background: 'var(--bg-app)', color: 'var(--text-primary)' }}
      onDragOver={handleWebDragOver}
      onDragLeave={handleWebDragLeave}
      onDrop={handleWebDrop}
    >
      {/* Hidden file input for web */}
      <input
        ref={fileInputRef}
        type="file"
        multiple
        accept=".jpg,.jpeg,.png,.gif,.svg,.webp,.avif,.heic,.heif,image/*"
        className="hidden"
        onChange={handleWebInputChange}
      />

      {/* Top Header */}
      <header
        className="flex h-13 shrink-0 items-center justify-between border-b px-4"
        style={{
          background: 'var(--bg-surface)',
          borderColor: 'var(--border-color)',
        }}
      >
        <div className="flex items-center gap-2.5">
          <img
            src="./icon-192.png"
            alt="Zippix"
            className="h-8 w-8"
            draggable={false}
          />
          <div className="flex items-baseline gap-1.5">
            <span className="text-[15px] font-semibold tracking-tight">Zippix</span>
            <span
              className="rounded px-1.5 py-0.5 text-[10px] font-medium"
              style={{
                background: 'var(--bg-subtle)',
                color: 'var(--text-secondary)',
              }}
            >
              疾压
            </span>
            <span
              className="rounded px-1.5 py-0.5 font-mono text-[10px]"
              style={{
                background: 'var(--bg-subtle)',
                color: 'var(--text-muted)',
              }}
            >
              v{appVersion}
            </span>
          </div>
        </div>

        <div className="flex items-center gap-2">
          {isDesktop &&
            updateState.info &&
            (updateState.status === 'available' ||
              updateState.status === 'downloading' ||
              updateState.status === 'ready') && (
              <button
                type="button"
                onClick={() => setUpdateModalOpen(true)}
                className="flex cursor-pointer items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs font-medium text-white transition-opacity hover:opacity-90"
                style={{
                  background:
                    updateState.status === 'ready'
                      ? 'var(--success)'
                      : 'var(--accent)',
                }}
              >
                {updateState.status === 'downloading' ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Sparkles className="h-3.5 w-3.5" />
                )}
                {updateState.status === 'ready'
                  ? `重启更新 v${updateState.info.version}`
                  : updateState.status === 'downloading'
                    ? `下载中${
                        updateState.progress?.percent != null
                          ? ` ${updateState.progress.percent}%`
                          : '…'
                      }`
                    : `发现新版本 v${updateState.info.version}`}
              </button>
            )}
          {!isDesktop && (
            <a
              href={RELEASES_URL}
              target="_blank"
              rel="noreferrer"
              className="flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)]"
              style={{
                borderColor: 'var(--border-color)',
                color: 'var(--text-primary)',
              }}
            >
              <ExternalLink className="h-3.5 w-3.5" />
              下载桌面端
            </a>
          )}
          <button
            type="button"
            onClick={() => setSettingsOpen(true)}
            className="flex cursor-pointer items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)]"
            style={{
              borderColor: 'var(--border-color)',
              color: 'var(--text-primary)',
            }}
          >
            <Settings className="h-3.5 w-3.5" />
            设置
          </button>
        </div>
      </header>

      {/* Main Dropzone & Task List */}
      <main
        className="relative flex-1 overflow-hidden"
        style={{
          background: isDragging ? 'var(--bg-dropzone-hover)' : 'var(--bg-dropzone)',
        }}
      >
        {/* Drag overlay */}
        {isDragging && (
          <div
            className="pointer-events-none absolute inset-3 z-20 flex flex-col items-center justify-center rounded-2xl border-2 border-dashed"
            style={{
              borderColor: 'var(--accent)',
              background: 'var(--accent-soft)',
            }}
          >
            <ImagePlus className="mb-2 h-10 w-10" style={{ color: 'var(--accent)' }} />
            <div className="text-sm font-medium" style={{ color: 'var(--accent)' }}>
              松开即可开始压缩
            </div>
          </div>
        )}

        {isScanning && (
          <div
            className="pointer-events-none absolute top-3 left-1/2 z-20 flex -translate-x-1/2 items-center gap-2 rounded-full border px-3.5 py-1.5 text-xs font-medium shadow-md"
            style={{
              background: 'var(--bg-surface)',
              borderColor: 'var(--border-color)',
              color: 'var(--text-primary)',
            }}
          >
            <Loader2 className="h-3.5 w-3.5 animate-spin" style={{ color: 'var(--accent)' }} />
            正在扫描目录中的图片…
          </div>
        )}

        {tasks.length === 0 ? (
          <div
            className="flex h-full cursor-pointer flex-col items-center justify-center gap-2 px-6 text-center"
            onClick={handleAddFiles}
          >
            <ImageIcon
              className="mb-1 h-12 w-12 opacity-65"
              strokeWidth={1.5}
              style={{ color: 'var(--text-secondary)' }}
            />
            <div className="text-base font-medium" style={{ color: 'var(--text-primary)' }}>
              拖入图片开始压缩
            </div>
            <div className="text-xs" style={{ color: 'var(--text-muted)' }}>
              支持 JPG / PNG / GIF / SVG / WebP / AVIF / HEIC 格式
              {isDesktop ? ' · 支持拖入文件夹' : ' · 纯浏览器本地处理，不上传图片'}
            </div>
          </div>
        ) : (
          <div className="flex h-full flex-col">
            <div className="flex-1 overflow-y-auto px-3 py-2">
              <div className="space-y-1.5">
                {tasks.map((task) => (
                  <TaskRow
                    key={task.id}
                    task={task}
                    isDesktop={isDesktop}
                    isRunning={isRunning}
                    onCompare={handleOpenCompare}
                    onReveal={handleRevealTask}
                    onDownload={handleDownloadTask}
                    onRecompress={handleRecompressOne}
                    onRemove={handleRemoveTask}
                  />
                ))}
              </div>
            </div>

            {/* Summary strip */}
            {summary.doneCount > 0 && (
              <div
                className="flex shrink-0 items-center justify-between border-t px-4 py-1.5 text-xs"
                style={{
                  background: 'var(--bg-surface)',
                  borderColor: 'var(--border-color)',
                  color: 'var(--text-secondary)',
                }}
              >
                <span>
                  已完成 {summary.doneCount} / {summary.total} 张
                </span>
                <span className="flex items-center gap-2">
                  <span>
                    {formatBytes(summary.totalIn)} → {formatBytes(summary.totalOut)}
                  </span>
                  {summary.savedBytes > 0 && (
                    <span
                      className="font-semibold"
                      style={{ color: 'var(--success)' }}
                    >
                      共节省 {formatBytes(summary.savedBytes)}（
                      {formatRatio(summary.totalIn, summary.totalOut).label}）
                    </span>
                  )}
                </span>
              </div>
            )}
          </div>
        )}
      </main>

      {/* Action Bar */}
      <div
        className="flex shrink-0 items-center justify-between border-t px-4 py-2.5"
        style={{
          background: 'var(--bg-control)',
          borderColor: 'var(--border-color)',
        }}
      >
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={handleAddFiles}
            className="flex cursor-pointer items-center gap-1.5 rounded-full px-4 py-1.5 text-sm font-medium text-white shadow-sm transition-colors"
            style={{ background: 'var(--accent)' }}
            onMouseEnter={(e) => {
              e.currentTarget.style.background = 'var(--accent-hover)';
            }}
            onMouseLeave={(e) => {
              e.currentTarget.style.background = 'var(--accent)';
            }}
          >
            <ImagePlus className="h-4 w-4" />
            添加图片
          </button>

          {isDesktop && (
            <button
              type="button"
              onClick={handleAddFolder}
              className="flex cursor-pointer items-center gap-1.5 rounded-full border px-3.5 py-1.5 text-sm font-medium transition-colors hover:bg-[var(--bg-hover)]"
              style={{
                borderColor: 'var(--border-color)',
                color: 'var(--text-primary)',
              }}
            >
              <FolderPlus className="h-4 w-4" />
              添加文件夹
            </button>
          )}

          {!isDesktop && summary.doneCount > 0 && (
            <button
              type="button"
              onClick={() => downloadAllAsZip(tasks)}
              className="flex cursor-pointer items-center gap-1.5 rounded-full border px-3.5 py-1.5 text-sm font-medium transition-colors hover:bg-[var(--bg-hover)]"
              style={{
                borderColor: 'var(--border-color)',
                color: 'var(--text-primary)',
              }}
            >
              <Archive className="h-4 w-4" />
              打包下载 (.zip)
            </button>
          )}
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={handleClearList}
            disabled={tasks.length === 0}
            className="flex cursor-pointer items-center gap-1.5 rounded-full border px-3.5 py-1.5 text-sm font-medium transition-colors hover:bg-[var(--bg-hover)] disabled:cursor-not-allowed disabled:opacity-45"
            style={{
              borderColor: 'var(--border-color)',
              color: 'var(--text-secondary)',
            }}
          >
            <Trash2 className="h-3.5 w-3.5" />
            清空列表
          </button>

          {isRunning ? (
            <button
              type="button"
              onClick={handleStop}
              className="flex cursor-pointer items-center gap-1.5 rounded-full border px-3.5 py-1.5 text-sm font-medium transition-colors"
              style={{
                borderColor: 'var(--danger)',
                background: 'var(--danger-soft)',
                color: 'var(--danger)',
              }}
            >
              <Square className="h-3.5 w-3.5 fill-current" />
              停止
            </button>
          ) : (
            <button
              type="button"
              onClick={handleRecompressAll}
              disabled={tasks.length === 0}
              className="flex cursor-pointer items-center gap-1.5 rounded-full border px-3.5 py-1.5 text-sm font-medium transition-colors hover:bg-[var(--bg-hover)] disabled:cursor-not-allowed disabled:opacity-45"
              style={{
                borderColor: 'var(--border-color)',
                color: 'var(--text-primary)',
              }}
            >
              <RefreshCw className="h-3.5 w-3.5" />
              再次压缩
            </button>
          )}
        </div>
      </div>

      {/* Bottom Settings Panel (2-row layout matching reference) */}
      <footer
        className="shrink-0 border-t"
        style={{
          background: 'var(--bg-control)',
          borderColor: 'var(--border-color)',
        }}
      >
        {/* Row 1: Resize + Compression mode */}
        <div
          className="grid min-h-[108px] grid-cols-[270px_1fr] border-b"
          style={{ borderColor: 'var(--border-color)' }}
        >
          {/* Resize */}
          <div
            className="space-y-2 border-r px-4 py-3 text-xs"
            style={{ borderColor: 'var(--border-color)' }}
          >
            <div className="flex items-center gap-2">
              <span
                className="flex w-12 shrink-0 items-center gap-1"
                style={{ color: 'var(--text-secondary)' }}
              >
                <MoveHorizontal className="h-3.5 w-3.5" />
                宽度
              </span>
              <input
                type="number"
                min={1}
                max={65535}
                placeholder="自动"
                value={compressSettings.width}
                onChange={(e) =>
                  setCompressSettings((s) => ({ ...s, width: e.target.value }))
                }
                className="h-7 w-full rounded-md border px-2.5 text-xs outline-none focus:border-[var(--accent)]"
                style={{
                  background: 'var(--bg-input)',
                  borderColor: 'var(--border-color)',
                  color: 'var(--text-primary)',
                }}
              />
            </div>

            <div className="flex items-center gap-2">
              <span
                className="flex w-12 shrink-0 items-center gap-1"
                style={{ color: 'var(--text-secondary)' }}
              >
                <MoveVertical className="h-3.5 w-3.5" />
                高度
              </span>
              <input
                type="number"
                min={1}
                max={65535}
                placeholder="自动"
                value={compressSettings.height}
                onChange={(e) =>
                  setCompressSettings((s) => ({ ...s, height: e.target.value }))
                }
                className="h-7 w-full rounded-md border px-2.5 text-xs outline-none focus:border-[var(--accent)]"
                style={{
                  background: 'var(--bg-input)',
                  borderColor: 'var(--border-color)',
                  color: 'var(--text-primary)',
                }}
              />
            </div>

            <div className="flex items-center gap-3 pt-0.5">
              <label className="flex cursor-pointer items-center gap-1.5 whitespace-nowrap">
                <input
                  type="checkbox"
                  checked={compressSettings.keepAspectRatio}
                  onChange={(e) =>
                    setCompressSettings((s) => ({
                      ...s,
                      keepAspectRatio: e.target.checked,
                    }))
                  }
                  className="h-3.5 w-3.5 accent-[var(--accent)]"
                />
                <span>保持原始宽高比</span>
              </label>

              <label
                className={`flex items-center gap-1 whitespace-nowrap ${
                  compressSettings.keepAspectRatio
                    ? 'cursor-not-allowed opacity-45'
                    : 'cursor-pointer'
                }`}
              >
                <input
                  type="radio"
                  name="resizeMode"
                  className="zippix-radio h-3.5 w-3.5"
                  disabled={compressSettings.keepAspectRatio}
                  checked={compressSettings.resizeMode === 'stretch'}
                  onChange={() =>
                    setCompressSettings((s) => ({ ...s, resizeMode: 'stretch' }))
                  }
                />
                <span>拉伸</span>
              </label>

              <label
                className={`flex items-center gap-1 whitespace-nowrap ${
                  compressSettings.keepAspectRatio
                    ? 'cursor-not-allowed opacity-45'
                    : 'cursor-pointer'
                }`}
              >
                <input
                  type="radio"
                  name="resizeMode"
                  className="zippix-radio h-3.5 w-3.5"
                  disabled={compressSettings.keepAspectRatio}
                  checked={compressSettings.resizeMode === 'crop'}
                  onChange={() =>
                    setCompressSettings((s) => ({ ...s, resizeMode: 'crop' }))
                  }
                />
                <span>裁剪</span>
              </label>
            </div>
          </div>

          {/* Compression Strength / Target Size */}
          <div className="flex flex-col justify-center gap-3 px-5 py-3 text-xs">
            <div className="flex items-center gap-5">
              <label className="flex cursor-pointer items-center gap-1.5 font-medium">
                <input
                  type="radio"
                  name="compressionKind"
                  className="zippix-radio"
                  checked={compressSettings.compressionKind === 'strength'}
                  onChange={() =>
                    setCompressSettings((s) => ({ ...s, compressionKind: 'strength' }))
                  }
                />
                <FastForward className="h-3.5 w-3.5" style={{ color: 'var(--text-secondary)' }} />
                <span>压缩强度</span>
              </label>

              <label className="flex cursor-pointer items-center gap-1.5 font-medium">
                <input
                  type="radio"
                  name="compressionKind"
                  className="zippix-radio"
                  checked={compressSettings.compressionKind === 'targetSize'}
                  onChange={() =>
                    setCompressSettings((s) => ({ ...s, compressionKind: 'targetSize' }))
                  }
                />
                <HardDrive className="h-3.5 w-3.5" style={{ color: 'var(--text-secondary)' }} />
                <span>文件大小</span>
              </label>

              {compressSettings.compressionKind === 'strength' && (() => {
                const s = compressSettings.strength;
                const hint =
                  s === 0
                    ? { text: '只转格式 / 尽量无损', accent: true }
                    : s <= 2
                      ? { text: '视觉无损（推荐）', accent: true }
                      : s <= 5
                        ? { text: '画质与体积均衡', accent: false }
                        : { text: '高压缩率', accent: false };
                return (
                  <span
                    className="rounded-full px-2 py-0.5 text-[11px] font-medium"
                    style={{
                      background: hint.accent ? 'var(--accent-soft)' : 'var(--bg-subtle)',
                      color: hint.accent ? 'var(--accent)' : 'var(--text-secondary)',
                    }}
                  >
                    {hint.text}
                  </span>
                );
              })()}
            </div>

            {compressSettings.compressionKind === 'strength' ? (
              <div className="relative pt-1">
                {sliderHover && (
                  <div
                    className="pointer-events-none absolute -top-6 -translate-x-1/2 rounded-md bg-neutral-900 px-2 py-0.5 text-[11px] font-medium text-white shadow"
                    style={{ left: `calc(${sliderPercent}% + ${(0.5 - compressSettings.strength / 10) * 16}px)` }}
                  >
                    {compressSettings.strength}
                  </div>
                )}
                <input
                  type="range"
                  min={0}
                  max={10}
                  step={1}
                  value={compressSettings.strength}
                  onMouseEnter={() => setSliderHover(true)}
                  onMouseLeave={() => setSliderHover(false)}
                  onFocus={() => setSliderHover(true)}
                  onBlur={() => setSliderHover(false)}
                  onChange={(e) =>
                    setCompressSettings((s) => ({
                      ...s,
                      strength: Number(e.target.value),
                    }))
                  }
                  className="zippix-slider"
                  style={{
                    background: `linear-gradient(to right, var(--accent) 0%, var(--accent) ${sliderPercent}%, var(--border-color) ${sliderPercent}%, var(--border-color) 100%)`,
                  }}
                />
                <div
                  className="mt-1.5 flex justify-between px-0.5 text-[11px]"
                  style={{ color: 'var(--text-muted)' }}
                >
                  {[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10].map((n) => (
                    <button
                      key={n}
                      type="button"
                      onClick={() =>
                        setCompressSettings((s) => ({ ...s, strength: n }))
                      }
                      className="cursor-pointer transition-colors hover:text-[var(--text-primary)]"
                      style={{
                        color:
                          compressSettings.strength === n
                            ? 'var(--text-primary)'
                            : undefined,
                        fontWeight: compressSettings.strength === n ? 600 : 400,
                      }}
                    >
                      {n}
                    </button>
                  ))}
                </div>
              </div>
            ) : (
              <div className="flex items-center gap-2">
                <span style={{ color: 'var(--text-secondary)' }}>不超过</span>
                <input
                  type="number"
                  min={1}
                  max={100000}
                  value={compressSettings.targetSizeValue}
                  onChange={(e) =>
                    setCompressSettings((s) => ({
                      ...s,
                      targetSizeValue: Math.max(1, Number(e.target.value) || 1),
                    }))
                  }
                  className="h-7 w-28 rounded-md border px-2.5 text-xs outline-none focus:border-[var(--accent)]"
                  style={{
                    background: 'var(--bg-input)',
                    borderColor: 'var(--border-color)',
                    color: 'var(--text-primary)',
                  }}
                />
                <select
                  value={compressSettings.targetSizeUnit}
                  onChange={(e) =>
                    setCompressSettings((s) => ({
                      ...s,
                      targetSizeUnit: e.target.value as 'KB' | 'MB',
                    }))
                  }
                  className="h-7 rounded-md border px-2 text-xs outline-none focus:border-[var(--accent)]"
                  style={{
                    background: 'var(--bg-input)',
                    borderColor: 'var(--border-color)',
                    color: 'var(--text-primary)',
                  }}
                >
                  <option value="KB">KB</option>
                  <option value="MB">MB</option>
                </select>
                <span style={{ color: 'var(--text-muted)' }}>
                  （自动二分逼近最高画质）
                </span>
              </div>
            )}
          </div>
        </div>

        {/* Row 2: Target format + Output path */}
        <div className="space-y-2.5 px-4 py-3 text-xs">
          <div className="flex flex-wrap items-center gap-4">
            <span
              className="flex w-20 shrink-0 items-center gap-1.5"
              style={{ color: 'var(--text-secondary)' }}
            >
              <ImageIcon className="h-3.5 w-3.5" />
              目标格式
            </span>
            <div className="flex flex-wrap items-center gap-4">
              {TARGET_FORMATS.map(({ value, label }) => {
                const disabled = value === 'heic' && !capabilities.heicEncode;
                return (
                  <label
                    key={value}
                    title={
                      disabled
                        ? isDesktop
                          ? '当前平台未内置 HEIC 编码器，macOS 原生支持'
                          : '网页版暂不支持输出 HEIC，请下载桌面端或选择 WebP / AVIF'
                        : undefined
                    }
                    className={`flex items-center gap-1.5 ${
                      disabled
                        ? 'cursor-not-allowed opacity-45'
                        : 'cursor-pointer'
                    }`}
                  >
                    <input
                      type="radio"
                      name="targetFormat"
                      className="zippix-radio"
                      disabled={disabled}
                      checked={compressSettings.targetFormat === value}
                      onChange={() =>
                        setCompressSettings((s) => ({ ...s, targetFormat: value }))
                      }
                    />
                    <span>{label}</span>
                  </label>
                );
              })}
            </div>
          </div>

          <div className="flex h-7 flex-nowrap items-center gap-4">
            <span
              className="flex w-20 shrink-0 items-center gap-1.5"
              style={{ color: 'var(--text-secondary)' }}
            >
              <FolderOpen className="h-3.5 w-3.5" />
              {isDesktop ? '保存路径' : '输出方式'}
            </span>

            {isDesktop ? (
              <div className="flex min-w-0 flex-1 flex-nowrap items-center gap-4">
                <label className="flex h-6 shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap">
                  <input
                    type="radio"
                    name="saveMode"
                    className="zippix-radio"
                    checked={compressSettings.saveMode === 'originalDir'}
                    onChange={() =>
                      setCompressSettings((s) => ({ ...s, saveMode: 'originalDir' }))
                    }
                  />
                  <span>原文件夹</span>
                </label>

                <label className="flex h-6 shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap">
                  <input
                    type="radio"
                    name="saveMode"
                    className="zippix-radio"
                    checked={compressSettings.saveMode === 'overwrite'}
                    onChange={() =>
                      setCompressSettings((s) => ({ ...s, saveMode: 'overwrite' }))
                    }
                  />
                  <span>覆盖原文件</span>
                </label>

                <label className="flex h-6 shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap">
                  <input
                    type="radio"
                    name="saveMode"
                    className="zippix-radio"
                    checked={compressSettings.saveMode === 'customDir'}
                    onChange={() => {
                      if (!compressSettings.customDir) {
                        handleChooseCustomDir();
                      } else {
                        setCompressSettings((s) => ({ ...s, saveMode: 'customDir' }));
                      }
                    }}
                  />
                  <span>自定义文件夹</span>
                </label>

                <span
                  className="h-4 w-px shrink-0"
                  style={{ background: 'var(--border-color)' }}
                  aria-hidden="true"
                />

                {compressSettings.saveMode === 'originalDir' && (
                  <label
                    className="flex h-6 shrink-0 items-center gap-1.5 whitespace-nowrap"
                    title={`示例：${buildOutputFileName('photo.png', appSettings.suffix, 'webp', false)}`}
                  >
                    <span style={{ color: 'var(--text-secondary)' }}>后缀</span>
                    <input
                      type="text"
                      value={appSettings.suffix}
                      onChange={(e) =>
                        handleUpdateAppSettings({ ...appSettings, suffix: e.target.value })
                      }
                      placeholder="-zippix"
                      className="h-6 w-20 rounded-md border px-2 font-mono text-[11px] outline-none focus:border-[var(--accent)]"
                      style={{
                        background: 'var(--bg-input)',
                        borderColor: 'var(--border-color)',
                        color: 'var(--text-primary)',
                      }}
                    />
                  </label>
                )}

                {compressSettings.saveMode === 'overwrite' && (
                  <span
                    className="inline-flex h-6 min-w-0 items-center gap-1.5 truncate rounded-md px-2 text-[11px] font-medium"
                    style={{
                      background: 'var(--warning-soft)',
                      color: 'var(--warning)',
                    }}
                    title="原子替换原文件，本会话内保留原图备份供「再次压缩」"
                  >
                    <AlertTriangle className="h-3 w-3 shrink-0" />
                    <span className="truncate">原子替换原文件（会话内保留原图备份）</span>
                  </span>
                )}

                {compressSettings.saveMode === 'customDir' && (
                  <div className="flex h-6 min-w-0 items-center gap-2.5">
                    <button
                      type="button"
                      onClick={handleChooseCustomDir}
                      className="h-6 max-w-[180px] shrink cursor-pointer truncate rounded-md border px-2 text-[11px] hover:bg-[var(--bg-hover)]"
                      style={{
                        borderColor: 'var(--border-color)',
                        color: 'var(--text-secondary)',
                      }}
                      title={compressSettings.customDir || '点击选择目录'}
                    >
                      {compressSettings.customDir || '选择目录…'}
                    </button>
                    <label
                      className="flex h-6 shrink-0 items-center gap-1.5 whitespace-nowrap"
                      title={`示例：${buildOutputFileName('photo.png', appSettings.suffix, 'webp', false)}`}
                    >
                      <span style={{ color: 'var(--text-secondary)' }}>后缀</span>
                      <input
                        type="text"
                        value={appSettings.suffix}
                        onChange={(e) =>
                          handleUpdateAppSettings({ ...appSettings, suffix: e.target.value })
                        }
                        placeholder="-zippix"
                        className="h-6 w-20 rounded-md border px-2 font-mono text-[11px] outline-none focus:border-[var(--accent)]"
                        style={{
                          background: 'var(--bg-input)',
                          borderColor: 'var(--border-color)',
                          color: 'var(--text-primary)',
                        }}
                      />
                    </label>
                  </div>
                )}
              </div>
            ) : (
              <div className="flex min-w-0 flex-1 flex-nowrap items-center gap-4">
                <label className="flex h-6 shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap">
                  <input
                    type="radio"
                    name="webSaveMode"
                    className="zippix-radio"
                    checked={compressSettings.webSaveMode === 'download'}
                    onChange={() =>
                      setCompressSettings((s) => ({ ...s, webSaveMode: 'download' }))
                    }
                  />
                  <span>浏览器下载 / 打包 ZIP</span>
                </label>

                <label
                  className={`flex h-6 shrink-0 items-center gap-1.5 whitespace-nowrap ${
                    capabilities.supportsDirectoryPicker
                      ? 'cursor-pointer'
                      : 'cursor-not-allowed opacity-45'
                  }`}
                  title={
                    capabilities.supportsDirectoryPicker
                      ? '将压缩结果直接写入本地目录'
                      : '当前浏览器不支持直接写入文件夹'
                  }
                >
                  <input
                    type="radio"
                    name="webSaveMode"
                    className="zippix-radio"
                    disabled={!capabilities.supportsDirectoryPicker}
                    checked={compressSettings.webSaveMode === 'directory'}
                    onChange={handleChooseCustomDir}
                  />
                  <span>
                    保存到文件夹
                    {compressSettings.webSaveMode === 'directory' &&
                      compressSettings.customDir &&
                      ` (${compressSettings.customDir})`}
                  </span>
                </label>

                <label
                  className="flex h-6 shrink-0 cursor-not-allowed items-center gap-1.5 whitespace-nowrap opacity-45"
                  title="覆盖原文件为桌面客户端能力，网页版不支持"
                >
                  <input
                    type="radio"
                    name="webSaveMode"
                    className="zippix-radio"
                    disabled
                    checked={false}
                    readOnly
                  />
                  <span>覆盖原文件（仅客户端）</span>
                </label>

                <span
                  className="h-4 w-px shrink-0"
                  style={{ background: 'var(--border-color)' }}
                  aria-hidden="true"
                />

                <label
                  className="flex h-6 shrink-0 items-center gap-1.5 whitespace-nowrap"
                  title={`示例：${buildOutputFileName('photo.png', appSettings.suffix, 'webp', false)}`}
                >
                  <span style={{ color: 'var(--text-secondary)' }}>后缀</span>
                  <input
                    type="text"
                    value={appSettings.suffix}
                    onChange={(e) =>
                      handleUpdateAppSettings({ ...appSettings, suffix: e.target.value })
                    }
                    placeholder="-zippix"
                    className="h-6 w-20 rounded-md border px-2 font-mono text-[11px] outline-none focus:border-[var(--accent)]"
                    style={{
                      background: 'var(--bg-input)',
                      borderColor: 'var(--border-color)',
                      color: 'var(--text-primary)',
                    }}
                  />
                </label>
              </div>
            )}
          </div>
        </div>
      </footer>

      {/* Modals */}
      <SettingsModal
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        settings={appSettings}
        onChange={handleUpdateAppSettings}
        capabilities={capabilities}
        appVersion={appVersion}
        isDesktop={isDesktop}
        updateState={updateState}
        onCheckUpdate={() => checkForUpdates({ silent: false })}
        onOpenUpdateModal={() => {
          setSettingsOpen(false);
          setUpdateModalOpen(true);
        }}
        onOpenExternalUrl={handleOpenExternalUrl}
      />

      <UpdateModal
        open={updateModalOpen}
        onClose={() => setUpdateModalOpen(false)}
        appVersion={appVersion}
        updateState={updateState}
        isRunning={isRunning}
        onInstallNow={handleInstallUpdate}
        onSkipVersion={handleSkipVersion}
        onOpenReleases={() => handleOpenExternalUrl(RELEASES_URL)}
      />

      <CompareModal
        task={compareTask}
        preview={previewData}
        loading={previewLoading}
        onClose={handleCloseCompare}
      />

      {/* Quiet version info for accessibility */}
      <span className="sr-only">Zippix {appVersion}</span>
    </div>
  );
}
