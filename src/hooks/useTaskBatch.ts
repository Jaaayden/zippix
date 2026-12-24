import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  cancelDesktopBatch,
  clearDesktopSessionBackups,
  listenDesktopDragDrop,
  listenDesktopOpenPaths,
  readDesktopThumbnail,
  scanDesktopPaths,
  startDesktopBatch,
  takeDesktopPendingOpenPaths,
} from '../adapters/tauriAdapter';
import {
  scanWebDrop,
  webWorkerPool,
  writeFileToDirectory,
} from '../adapters/webAdapter';
import type {
  AppSettings,
  CompressSettings,
  ImageTask,
  PlatformCapabilities,
  TaskFilter,
} from '../types';
import { toEngineOptions } from '../utils/format';

let idSeq = 1;
function nextTaskId(): string {
  return `task-${Date.now()}-${idSeq++}`;
}

interface UseTaskBatchParams {
  isDesktop: boolean;
  compressSettingsRef: React.MutableRefObject<CompressSettings>;
  appSettingsRef: React.MutableRefObject<AppSettings>;
  capabilitiesRef: React.MutableRefObject<PlatformCapabilities>;
  webDirHandleRef: React.MutableRefObject<FileSystemDirectoryHandle | null>;
  onBatchStarted?: () => void;
}

export function useTaskBatch({
  isDesktop,
  compressSettingsRef,
  appSettingsRef,
  capabilitiesRef,
  webDirHandleRef,
  onBatchStarted,
}: UseTaskBatchParams) {
  const [tasks, setTasks] = useState<ImageTask[]>([]);
  const [filter, setFilter] = useState<TaskFilter>('all');
  const [isDragging, setIsDragging] = useState(false);
  const [isScanning, setIsScanning] = useState(false);
  const [isRunning, setIsRunning] = useState(false);

  const tasksRef = useRef<ImageTask[]>([]);
  const activeBatchIdRef = useRef<string | null>(null);
  const isRunningRef = useRef(isRunning);
  const queuedTasksRef = useRef<ImageTask[]>([]);
  const isQueueDrainingRef = useRef(false);
  const stopRequestedRef = useRef(false);
  const enqueueBatchRef = useRef<(list: ImageTask[]) => Promise<void>>(async () => {});
  const onBatchStartedRef = useRef(onBatchStarted);
  const sessionGenRef = useRef(0);
  const pendingUpdatesRef = useRef<Map<string, Partial<ImageTask>>>(new Map());
  const flushTimerRef = useRef<number | null>(null);
  const pendingThumbsRef = useRef<Map<string, string>>(new Map());
  const thumbTimerRef = useRef<number | null>(null);

  // On-demand visible-window desktop thumbnail queue
  const requestedThumbIdsRef = useRef<Set<string>>(new Set());
  const thumbQueueRef = useRef<Array<{ id: string; path: string }>>([]);
  const activeThumbWorkersRef = useRef(0);

  useEffect(() => {
    isRunningRef.current = isRunning;
  }, [isRunning]);
  useEffect(() => {
    tasksRef.current = tasks;
  }, [tasks]);
  useEffect(() => {
    onBatchStartedRef.current = onBatchStarted;
  }, [onBatchStarted]);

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
        thumbTimerRef.current = window.setTimeout(flushPendingThumbs, 100);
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

  const pumpThumbQueue = useCallback(() => {
    if (!isDesktop) return;
    const maxConcurrency = 2;
    while (
      activeThumbWorkersRef.current < maxConcurrency &&
      thumbQueueRef.current.length > 0
    ) {
      const gen = sessionGenRef.current;
      activeThumbWorkersRef.current += 1;
      const runWorker = async () => {
        try {
          while (thumbQueueRef.current.length > 0) {
            if (sessionGenRef.current !== gen) return;
            const item = thumbQueueRef.current.shift();
            if (!item) break;
            const url = await readDesktopThumbnail(item.path);
            if (sessionGenRef.current !== gen) return;
            if (url) queueThumbnailUpdate(item.id, url);
          }
        } finally {
          activeThumbWorkersRef.current -= 1;
          if (sessionGenRef.current === gen && thumbQueueRef.current.length > 0) {
            pumpThumbQueue();
          } else if (sessionGenRef.current === gen) {
            flushPendingThumbs();
          }
        }
      };
      void runWorker();
    }
  }, [isDesktop, queueThumbnailUpdate, flushPendingThumbs]);

  const ensureThumbnailsVisible = useCallback(
    (visibleTasks: ImageTask[]) => {
      if (!isDesktop || visibleTasks.length === 0) return;
      let added = false;
      for (const t of visibleTasks) {
        if (!t.sourcePath || t.thumbnailUrl) continue;
        if (requestedThumbIdsRef.current.has(t.id)) continue;
        requestedThumbIdsRef.current.add(t.id);
        thumbQueueRef.current.push({ id: t.id, path: t.sourcePath });
        added = true;
      }
      if (added) {
        pumpThumbQueue();
      }
    },
    [isDesktop, pumpThumbQueue]
  );

  const runSingleChunk = useCallback(
    async (targetTasks: ImageTask[], gen: number) => {
      if (targetTasks.length === 0 || sessionGenRef.current !== gen) return;
      const cs = compressSettingsRef.current;
      const as = appSettingsRef.current;
      const caps = capabilitiesRef.current;

      onBatchStartedRef.current?.();
      const engineOpts = toEngineOptions(cs, as.preserveExif, as.preserveIcc);
      const batchId = `batch-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
      activeBatchIdRef.current = batchId;

      if (isDesktop) {
        try {
          await startDesktopBatch(
            batchId,
            targetTasks,
            engineOpts,
            {
              mode: cs.saveMode,
              customDir:
                cs.saveMode === 'customDir' && cs.customDir ? cs.customDir : null,
              suffix: as.suffix,
            },
            as.threads,
            (ev) => {
              if (sessionGenRef.current !== gen) return;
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
                queueTaskUpdate(ev.data.id, {
                  status: 'error',
                  error: ev.data.error,
                });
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
          }
        }
      } else {
        const workerCount =
          as.threads > 0 ? as.threads : Math.max(1, Math.min(caps.cpuCount, 6));
        const taskById = new Map(targetTasks.map((t) => [t.id, t]));
        try {
          await webWorkerPool.run(
            targetTasks,
            engineOpts,
            as.suffix,
            workerCount,
            {
              onStarted: (id) => {
                if (sessionGenRef.current !== gen) return;
                queueTaskUpdate(id, { status: 'processing' });
              },
              onCompleted: (id, payload) => {
                if (sessionGenRef.current !== gen) return;
                if (
                  cs.webSaveMode === 'directory' &&
                  webDirHandleRef.current &&
                  payload.outputBytes
                ) {
                  const task = taskById.get(id);
                  writeFileToDirectory(
                    webDirHandleRef.current,
                    payload.outputName,
                    payload.outputBytes,
                    task?.relativePath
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
                if (sessionGenRef.current !== gen) return;
                queueTaskUpdate(id, { status: 'error', error });
              },
              onCancelled: (id) => {
                if (sessionGenRef.current !== gen) return;
                queueTaskUpdate(id, { status: 'cancelled' });
              },
            }
          );
        } finally {
          flushPendingUpdates();
          if (activeBatchIdRef.current === batchId) {
            activeBatchIdRef.current = null;
          }
        }
      }
    },
    [
      isDesktop,
      compressSettingsRef,
      appSettingsRef,
      capabilitiesRef,
      webDirHandleRef,
      queueTaskUpdate,
      flushPendingUpdates,
    ]
  );

  const enqueueBatch = useCallback(
    async (targetTasks: ImageTask[]) => {
      if (targetTasks.length === 0) return;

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

      // Avoid double-enqueueing the same task ID while it is already waiting in the queue
      const queuedIds = new Set(queuedTasksRef.current.map((t) => t.id));
      for (const task of targetTasks) {
        if (!queuedIds.has(task.id)) {
          queuedTasksRef.current.push(task);
          queuedIds.add(task.id);
        }
      }

      if (isQueueDrainingRef.current) {
        return;
      }

      isQueueDrainingRef.current = true;
      stopRequestedRef.current = false;
      setIsRunning(true);
      const gen = sessionGenRef.current;

      try {
        while (
          queuedTasksRef.current.length > 0 &&
          sessionGenRef.current === gen &&
          !stopRequestedRef.current
        ) {
          const nextChunk = queuedTasksRef.current.splice(0, queuedTasksRef.current.length);
          await runSingleChunk(nextChunk, gen);
        }
      } finally {
        isQueueDrainingRef.current = false;
        activeBatchIdRef.current = null;
        if (sessionGenRef.current === gen) {
          stopRequestedRef.current = false;
          setIsRunning(false);
        }
      }
    },
    [runSingleChunk]
  );

  useEffect(() => {
    enqueueBatchRef.current = enqueueBatch;
  }, [enqueueBatch]);

  const addDesktopPaths = useCallback(async (paths: string[]) => {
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

    const existingByPath = new Map<string, ImageTask>();
    for (const t of tasksRef.current) {
      if (t.sourcePath) existingByPath.set(t.sourcePath, t);
    }

    const brandNew: ImageTask[] = [];
    const existingIdle: ImageTask[] = [];
    const seenNew = new Set<string>();

    for (const f of scanned) {
      const existing = existingByPath.get(f.path);
      if (existing) {
        if (existing.status !== 'pending' && existing.status !== 'processing') {
          existingIdle.push(existing);
        }
        continue;
      }
      if (seenNew.has(f.path)) continue;
      seenNew.add(f.path);
      brandNew.push({
        id: nextTaskId(),
        name: f.name,
        sourcePath: f.path,
        relativePath: f.relativePath ?? undefined,
        originalSize: f.size,
        inputFormat: f.format,
        status: 'pending',
      });
    }

    if (brandNew.length > 0) {
      setTasks((prev) => [...prev, ...brandNew]);
      await enqueueBatchRef.current(brandNew);
    } else if (existingIdle.length > 0) {
      await enqueueBatchRef.current(existingIdle);
    }
  }, []);

  const addWebFiles = useCallback(
    async (
      scanned: Array<{
        file: File;
        relativePath?: string;
        format: ImageTask['inputFormat'];
      }>
    ) => {
      if (scanned.length === 0) return;
      const webKey = (file: File, relativePath?: string) =>
        `${relativePath ?? file.name}::${file.size}::${file.lastModified}`;

      const existingByKey = new Map<string, ImageTask>();
      for (const t of tasksRef.current) {
        if (t.file) existingByKey.set(webKey(t.file, t.relativePath), t);
      }

      const brandNew: ImageTask[] = [];
      const existingIdle: ImageTask[] = [];
      const seenNew = new Set<string>();

      for (const { file, relativePath, format } of scanned) {
        const key = webKey(file, relativePath);
        const existing = existingByKey.get(key);
        if (existing) {
          if (existing.status !== 'pending' && existing.status !== 'processing') {
            existingIdle.push(existing);
          }
          continue;
        }
        if (seenNew.has(key)) continue;
        seenNew.add(key);
        const canPreview = format !== 'heic';
        const thumbnailUrl = canPreview ? URL.createObjectURL(file) : undefined;
        brandNew.push({
          id: nextTaskId(),
          name: file.name || `image-${Date.now()}.${format === 'jpeg' ? 'jpg' : format}`,
          file,
          relativePath,
          originalSize: file.size,
          inputFormat: format,
          status: 'pending',
          thumbnailUrl,
        });
      }

      if (brandNew.length > 0) {
        setTasks((prev) => [...prev, ...brandNew]);
        await enqueueBatchRef.current(brandNew);
      } else if (existingIdle.length > 0) {
        await enqueueBatchRef.current(existingIdle);
      }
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
        void addDesktopPaths(paths);
      },
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, [isDesktop, addDesktopPaths]);

  // macOS Dock drop / Open With / CLI launch paths
  useEffect(() => {
    if (!isDesktop) return;
    let active = true;
    let unlisten: (() => void) | null = null;
    listenDesktopOpenPaths((paths) => {
      if (active) void addDesktopPaths(paths);
    }).then((fn) => {
      if (!active) {
        fn();
        return;
      }
      unlisten = fn;
      void takeDesktopPendingOpenPaths().then((pending) => {
        if (active && pending.length > 0) {
          void addDesktopPaths(pending);
        }
      });
    });
    return () => {
      active = false;
      unlisten?.();
    };
  }, [isDesktop, addDesktopPaths]);

  const handleWebDragOver = useCallback(
    (e: React.DragEvent) => {
      if (isDesktop) return;
      e.preventDefault();
      setIsDragging(true);
    },
    [isDesktop]
  );

  const handleWebDragLeave = useCallback(
    (e: React.DragEvent) => {
      if (isDesktop) return;
      if (e.currentTarget === e.target) setIsDragging(false);
    },
    [isDesktop]
  );

  const handleWebDrop = useCallback(
    async (e: React.DragEvent) => {
      if (isDesktop) return;
      e.preventDefault();
      setIsDragging(false);
      const scanned = await scanWebDrop(e.dataTransfer);
      await addWebFiles(scanned);
    },
    [isDesktop, addWebFiles]
  );

  const handleStop = useCallback(() => {
    stopRequestedRef.current = true;
    const unstarted = queuedTasksRef.current.splice(0, queuedTasksRef.current.length);
    if (unstarted.length > 0) {
      const unstartedIds = new Set(unstarted.map((t) => t.id));
      setTasks((prev) =>
        prev.map((t) => (unstartedIds.has(t.id) ? { ...t, status: 'cancelled' } : t))
      );
    }

    const id = activeBatchIdRef.current;
    if (isDesktop) {
      if (id) cancelDesktopBatch(id).catch(() => {});
    } else {
      webWorkerPool.cancel();
      activeBatchIdRef.current = null;
      isQueueDrainingRef.current = false;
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
  }, [isDesktop, flushPendingUpdates]);

  const handleClearList = useCallback(() => {
    sessionGenRef.current += 1;
    queuedTasksRef.current = [];
    stopRequestedRef.current = false;
    isQueueDrainingRef.current = false;
    pendingUpdatesRef.current.clear();
    pendingThumbsRef.current.clear();
    requestedThumbIdsRef.current.clear();
    thumbQueueRef.current = [];
    if (flushTimerRef.current !== null) {
      window.clearTimeout(flushTimerRef.current);
      flushTimerRef.current = null;
    }
    if (thumbTimerRef.current !== null) {
      window.clearTimeout(thumbTimerRef.current);
      thumbTimerRef.current = null;
    }
    if (isRunningRef.current || activeBatchIdRef.current) {
      const id = activeBatchIdRef.current;
      if (isDesktop) {
        if (id) cancelDesktopBatch(id).catch(() => {});
      } else {
        webWorkerPool.cancel();
      }
      activeBatchIdRef.current = null;
      setIsRunning(false);
    }
    setTasks((prev) => {
      if (!isDesktop) {
        for (const t of prev) {
          if (t.thumbnailUrl?.startsWith('blob:')) URL.revokeObjectURL(t.thumbnailUrl);
        }
      }
      return [];
    });
    if (isDesktop) {
      clearDesktopSessionBackups().catch(() => {});
    }
    setFilter('all');
  }, [isDesktop]);

  const handleClearCompleted = useCallback(() => {
    const current = tasksRef.current;
    const removed = current.filter(
      (t) => t.status === 'done' || t.status === 'skipped'
    );
    if (removed.length === 0) return;

    const removedIds = new Set(removed.map((t) => t.id));
    for (const t of removed) {
      requestedThumbIdsRef.current.delete(t.id);
      if (!isDesktop && t.thumbnailUrl?.startsWith('blob:')) {
        URL.revokeObjectURL(t.thumbnailUrl);
      }
    }
    queuedTasksRef.current = queuedTasksRef.current.filter(
      (t) => !removedIds.has(t.id)
    );
    const remainingCount = current.length - removed.length;
    setTasks((prev) => prev.filter((t) => !removedIds.has(t.id)));

    if (remainingCount === 0 && isDesktop) {
      clearDesktopSessionBackups().catch(() => {});
    }
    if (remainingCount === 0 || filter === 'done' || filter === 'skipped') {
      setFilter('all');
    }
  }, [isDesktop, filter]);

  const handleRecompressAll = useCallback(() => {
    if (tasks.length === 0) return;
    void enqueueBatch(tasks);
  }, [tasks, enqueueBatch]);

  const handleRetryFailed = useCallback(() => {
    const failed = tasks.filter((t) => t.status === 'error');
    if (failed.length === 0) return;
    setFilter('all');
    void enqueueBatch(failed);
  }, [tasks, enqueueBatch]);

  const handleRecompressOne = useCallback(
    (task: ImageTask) => {
      void enqueueBatch([task]);
    },
    [enqueueBatch]
  );

  const handleRemoveTask = useCallback((id: string) => {
    requestedThumbIdsRef.current.delete(id);
    queuedTasksRef.current = queuedTasksRef.current.filter((t) => t.id !== id);
    setTasks((prev) => {
      const target = prev.find((t) => t.id === id);
      if (target?.thumbnailUrl?.startsWith('blob:')) {
        URL.revokeObjectURL(target.thumbnailUrl);
      }
      return prev.filter((t) => t.id !== id);
    });
  }, []);

  const isAttentionTask = (t: ImageTask): boolean =>
    t.status === 'error' || t.status === 'cancelled' || Boolean(t.note);

  const counts = useMemo(() => {
    let done = 0;
    let skipped = 0;
    let error = 0;
    let attention = 0;
    let totalIn = 0;
    let totalOut = 0;
    for (const t of tasks) {
      if (t.status === 'done') {
        done += 1;
        totalIn += t.originalSize;
        totalOut += t.outputSize ?? t.originalSize;
      } else if (t.status === 'skipped') {
        skipped += 1;
        totalIn += t.originalSize;
        totalOut += t.outputSize ?? t.originalSize;
      } else if (t.status === 'error') {
        error += 1;
      }
      if (isAttentionTask(t)) {
        attention += 1;
      }
    }
    return {
      total: tasks.length,
      done,
      skipped,
      attention,
      error,
      completed: done + skipped,
      totalIn,
      totalOut,
      savedBytes: Math.max(0, totalIn - totalOut),
    };
  }, [tasks]);

  const filteredTasks = useMemo(() => {
    if (filter === 'all') return tasks;
    if (filter === 'attention') return tasks.filter(isAttentionTask);
    return tasks.filter((t) => t.status === filter);
  }, [tasks, filter]);

  return {
    tasks,
    filteredTasks,
    filter,
    setFilter,
    counts,
    isDragging,
    isScanning,
    isRunning,
    isRunningRef,
    addDesktopPaths,
    addWebFiles,
    ensureThumbnailsVisible,
    handleWebDragOver,
    handleWebDragLeave,
    handleWebDrop,
    handleStop,
    handleClearCompleted,
    handleClearList,
    handleRecompressAll,
    handleRetryFailed,
    handleRecompressOne,
    handleRemoveTask,
  };
}
