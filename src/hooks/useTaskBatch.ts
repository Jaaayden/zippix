import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  cancelDesktopBatch,
  clearDesktopSessionBackups,
  dismissDesktopSessionBackups,
  getDesktopThumbnailUrl,
  listenDesktopDragDrop,
  listenDesktopOpenPaths,
  restoreDesktopOriginals,
  scanDesktopPaths,
  startDesktopBatch,
  takeDesktopPendingOpenPaths,
} from '../adapters/tauriAdapter';
import {
  detectWebFileAnimation,
  scanWebDrop,
  webWorkerPool,
  writeFileToDirectory,
} from '../adapters/webAdapter';
import type { AnimatedPromptChoice } from '../components/AnimatedGuardModal';
import type {
  AppSettings,
  BatchTaskOverride,
  CompressSettings,
  ImageTask,
  PlatformCapabilities,
  TaskFilter,
} from '../types';
import { toEngineOptions } from '../utils/format';
import { normalizePathKey } from '../utils/platform';

let idSeq = 1;
function nextTaskId(): string {
  return `task-${Date.now()}-${idSeq++}`;
}

function isResizeActive(cs: CompressSettings): boolean {
  const w = parseInt(cs.width.trim(), 10);
  const h = parseInt(cs.height.trim(), 10);
  return (Number.isFinite(w) && w > 0) || (Number.isFinite(h) && h > 0);
}

function wouldLoseAnimation(task: ImageTask, cs: CompressSettings): boolean {
  if (!task.animationKind) return false;
  const keepsSameFormat =
    cs.targetFormat === 'original' || cs.targetFormat === task.inputFormat;
  if (!keepsSameFormat) return true;
  if (task.animationKind !== 'gif' && isResizeActive(cs)) return true;
  return false;
}

export function isAttentionTask(t: ImageTask): boolean {
  return t.status === 'error' || t.status === 'cancelled' || Boolean(t.note);
}

interface PendingAnimatedPrompt {
  allTasks: ImageTask[];
  animatedTasks: ImageTask[];
  isNewDrop: boolean;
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
  const [isRestoring, setIsRestoring] = useState(false);
  const [selectionMode, setSelectionMode] = useState(false);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(() => new Set());
  const [pendingAnimatedPrompt, setPendingAnimatedPrompt] =
    useState<PendingAnimatedPrompt | null>(null);

  const tasksRef = useRef<ImageTask[]>([]);
  const activeBatchIdRef = useRef<string | null>(null);
  const isRunningRef = useRef(isRunning);
  const isRestoringRef = useRef(false);
  const pendingAnimatedQueueRef = useRef<PendingAnimatedPrompt[]>([]);
  const queuedTasksRef = useRef<ImageTask[]>([]);
  const queuedOverridesRef = useRef<Map<string, BatchTaskOverride>>(new Map());
  const isQueueDrainingRef = useRef(false);
  const stopRequestedRef = useRef(false);
  const enqueueBatchWithGuardRef = useRef<
    (list: ImageTask[], opts?: { isNewDrop?: boolean }) => Promise<void>
  >(async () => {});
  const onBatchStartedRef = useRef(onBatchStarted);
  const sessionGenRef = useRef(0);
  const pendingUpdatesRef = useRef<Map<string, Partial<ImageTask>>>(new Map());
  const flushTimerRef = useRef<number | null>(null);
  const lastClickedIdRef = useRef<string | null>(null);

  useEffect(() => {
    isRunningRef.current = isRunning;
  }, [isRunning]);
  useEffect(() => {
    tasksRef.current = tasks;
    if (tasks.length === 0) {
      setSelectionMode(false);
      setSelectedIds((prev) => (prev.size > 0 ? new Set() : prev));
      lastClickedIdRef.current = null;
    }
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

  useEffect(() => {
    return () => {
      if (flushTimerRef.current !== null) window.clearTimeout(flushTimerRef.current);
    };
  }, []);

  const runSingleChunk = useCallback(
    async (
      targetTasks: ImageTask[],
      gen: number,
      chunkOverrides?: Map<string, BatchTaskOverride>
    ) => {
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
                  canRestore: d.canRestore,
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
            },
            chunkOverrides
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
        const usedDirPaths = new Set<string>();
        const pendingWrites: Promise<void>[] = [];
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
                  const dirHandle = webDirHandleRef.current;
                  const outBytes = payload.outputBytes;
                  const relNorm = (task?.relativePath ?? '').replace(/\\/g, '/');
                  const lastSlash = relNorm.lastIndexOf('/');
                  const dirKey = lastSlash > 0 ? relNorm.slice(0, lastSlash).toLowerCase() : '';
                  let targetFileName = payload.outputName;
                  let renamed = false;
                  const rawKey = `${dirKey}/${targetFileName.toLowerCase()}`;
                  if (usedDirPaths.has(rawKey)) {
                    const dot = payload.outputName.lastIndexOf('.');
                    const hasExt = dot > 0;
                    const stem = hasExt
                      ? payload.outputName.slice(0, dot)
                      : payload.outputName;
                    const ext = hasExt ? payload.outputName.slice(dot) : '';
                    for (let idx = 1; idx < 100_000; idx++) {
                      const candidate = `${stem} (${idx})${ext}`;
                      if (!usedDirPaths.has(`${dirKey}/${candidate.toLowerCase()}`)) {
                        targetFileName = candidate;
                        renamed = true;
                        break;
                      }
                    }
                  }
                  usedDirPaths.add(`${dirKey}/${targetFileName.toLowerCase()}`);
                  const collisionNote = renamed
                    ? `Saved as ${targetFileName} to avoid overwriting existing file`
                    : null;
                  const finalNote = collisionNote
                    ? payload.note
                      ? `${payload.note}; ${collisionNote}`
                      : collisionNote
                    : payload.note ?? undefined;
                  const writePromise = writeFileToDirectory(
                    dirHandle,
                    targetFileName,
                    outBytes,
                    task?.relativePath
                  )
                    .then(() => {
                      if (sessionGenRef.current !== gen) return;
                      queueTaskUpdate(id, {
                        status: payload.skippedNoSavings ? 'skipped' : 'done',
                        outputBytes: outBytes,
                        outputName: targetFileName,
                        outputFormat: payload.outputFormat,
                        outputSize: payload.outputSize,
                        originalWidth: payload.originalWidth,
                        originalHeight: payload.originalHeight,
                        outputWidth: payload.outputWidth,
                        outputHeight: payload.outputHeight,
                        elapsedMs: payload.elapsedMs,
                        note: finalNote,
                      });
                    })
                    .catch((err) => {
                      if (sessionGenRef.current !== gen) return;
                      const msg = err instanceof Error ? err.message : String(err);
                      queueTaskUpdate(id, {
                        status: 'error',
                        error: `Failed to write to folder: ${msg}`,
                        outputBytes: outBytes,
                        outputName: targetFileName,
                        outputFormat: payload.outputFormat,
                        outputSize: payload.outputSize,
                        originalWidth: payload.originalWidth,
                        originalHeight: payload.originalHeight,
                        outputWidth: payload.outputWidth,
                        outputHeight: payload.outputHeight,
                        elapsedMs: payload.elapsedMs,
                      });
                    });
                  pendingWrites.push(writePromise);
                } else {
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
                }
              },
              onFailed: (id, error) => {
                if (sessionGenRef.current !== gen) return;
                queueTaskUpdate(id, { status: 'error', error });
              },
              onCancelled: (id) => {
                if (sessionGenRef.current !== gen) return;
                queueTaskUpdate(id, { status: 'cancelled' });
              },
            },
            chunkOverrides
          );
          if (pendingWrites.length > 0) {
            await Promise.allSettled(pendingWrites);
          }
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
    async (
      targetTasks: ImageTask[],
      taskOverrides?: Map<string, BatchTaskOverride>
    ) => {
      if (targetTasks.length === 0 || isRestoringRef.current) return;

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

      if (taskOverrides) {
        for (const [id, ov] of taskOverrides) {
          queuedOverridesRef.current.set(id, ov);
        }
      }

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
      isRunningRef.current = true;
      setIsRunning(true);
      const gen = sessionGenRef.current;

      try {
        while (
          queuedTasksRef.current.length > 0 &&
          sessionGenRef.current === gen &&
          !stopRequestedRef.current
        ) {
          const nextChunk = queuedTasksRef.current.splice(0, queuedTasksRef.current.length);
          const chunkOverrides = new Map<string, BatchTaskOverride>();
          for (const t of nextChunk) {
            const ov = queuedOverridesRef.current.get(t.id);
            if (ov) {
              chunkOverrides.set(t.id, ov);
              queuedOverridesRef.current.delete(t.id);
            }
          }
          await runSingleChunk(
            nextChunk,
            gen,
            chunkOverrides.size > 0 ? chunkOverrides : undefined
          );
        }
      } finally {
        isQueueDrainingRef.current = false;
        activeBatchIdRef.current = null;
        if (sessionGenRef.current === gen) {
          stopRequestedRef.current = false;
          isRunningRef.current = false;
          setIsRunning(false);
        }
      }
    },
    [runSingleChunk]
  );

  const pruneAnimatedQueue = useCallback((removedIds: Set<string>) => {
    if (removedIds.size === 0 || pendingAnimatedQueueRef.current.length === 0) return;
    const nextQueue: PendingAnimatedPrompt[] = [];
    for (const item of pendingAnimatedQueueRef.current) {
      const animatedTasks = item.animatedTasks.filter((t) => !removedIds.has(t.id));
      const allTasks = item.allTasks.filter((t) => !removedIds.has(t.id));
      if (allTasks.length > 0 && animatedTasks.length > 0) {
        nextQueue.push({ ...item, allTasks, animatedTasks });
      } else if (allTasks.length > 0) {
        // Remaining tasks are all static; enqueue them immediately instead of dropping them
        void enqueueBatch(allTasks);
      }
    }
    pendingAnimatedQueueRef.current = nextQueue;
    setPendingAnimatedPrompt(nextQueue[0] ?? null);
  }, [enqueueBatch]);

  const enqueueBatchWithGuard = useCallback(
    async (targetTasks: ImageTask[], opts?: { isNewDrop?: boolean }) => {
      if (targetTasks.length === 0 || isRestoringRef.current) return;
      const cs = compressSettingsRef.current;
      const animatedTasks = targetTasks.filter((t) => wouldLoseAnimation(t, cs));
      if (animatedTasks.length > 0) {
        const item: PendingAnimatedPrompt = {
          allTasks: targetTasks,
          animatedTasks,
          isNewDrop: Boolean(opts?.isNewDrop),
        };
        pendingAnimatedQueueRef.current.push(item);
        setPendingAnimatedPrompt(pendingAnimatedQueueRef.current[0] ?? null);
        return;
      }
      await enqueueBatch(targetTasks);
    },
    [compressSettingsRef, enqueueBatch]
  );

  const resolveAnimatedPrompt = useCallback(
    (choice: AnimatedPromptChoice) => {
      if (isRestoringRef.current) return;
      const pending = pendingAnimatedQueueRef.current.shift() ?? null;
      setPendingAnimatedPrompt(pendingAnimatedQueueRef.current[0] ?? null);
      if (!pending) return;

      const liveIds = new Set(tasksRef.current.map((t) => t.id));
      const allTasks = pending.allTasks.filter((t) => liveIds.has(t.id));
      const animatedTasks = pending.animatedTasks.filter((t) => liveIds.has(t.id));
      if (allTasks.length === 0) return;

      const animIdSet = new Set(animatedTasks.map((t) => t.id));
      if (choice === 'cancel') {
        if (pending.isNewDrop) {
          const allIds = new Set(allTasks.map((t) => t.id));
          setTasks((prev) =>
            prev.map((t) => (allIds.has(t.id) ? { ...t, status: 'cancelled' } : t))
          );
        }
        return;
      }

      if (choice === 'convert') {
        void enqueueBatch(allTasks);
        return;
      }

      if (choice === 'keepFormat') {
        const overrides = new Map<string, BatchTaskOverride>();
        for (const t of animatedTasks) {
          overrides.set(t.id, {
            targetFormatOverride: 'original',
            skipResize: t.animationKind !== 'gif',
          });
        }
        void enqueueBatch(allTasks, overrides);
        return;
      }

      if (choice === 'skip') {
        if (pending.isNewDrop) {
          setTasks((prev) =>
            prev.map((t) =>
              animIdSet.has(t.id)
                ? {
                    ...t,
                    status: 'cancelled',
                    note: 'Animated image skipped (kept untouched)',
                  }
                : t
            )
          );
        }
        const remaining = allTasks.filter((t) => !animIdSet.has(t.id));
        if (remaining.length > 0) {
          void enqueueBatch(remaining);
        }
      }
    },
    [enqueueBatch]
  );

  useEffect(() => {
    enqueueBatchWithGuardRef.current = enqueueBatchWithGuard;
  }, [enqueueBatchWithGuard]);

  const addDesktopPaths = useCallback(async (paths: string[]) => {
    if (paths.length === 0 || isRestoringRef.current) return;
    const gen = sessionGenRef.current;
    setIsScanning(true);
    let scanned;
    try {
      scanned = await scanDesktopPaths(paths);
    } finally {
      setIsScanning(false);
    }
    if (sessionGenRef.current !== gen || scanned.length === 0 || isRestoringRef.current) {
      return;
    }

    const existingByPath = new Map<string, ImageTask>();
    for (const t of tasksRef.current) {
      if (t.sourcePath) existingByPath.set(normalizePathKey(t.sourcePath), t);
    }

    const brandNew: ImageTask[] = [];
    const existingIdle: ImageTask[] = [];
    const seenNew = new Set<string>();

    for (const f of scanned) {
      const key = normalizePathKey(f.path);
      const existing = existingByPath.get(key);
      if (existing) {
        if (existing.status !== 'pending' && existing.status !== 'processing') {
          existingIdle.push(existing);
        }
        continue;
      }
      if (seenNew.has(key)) continue;
      seenNew.add(key);
      brandNew.push({
        id: nextTaskId(),
        name: f.name,
        sourcePath: f.path,
        relativePath: f.relativePath ?? undefined,
        originalSize: f.size,
        inputFormat: f.format,
        animationKind: f.animationKind ?? undefined,
        status: 'pending',
        thumbnailUrl: getDesktopThumbnailUrl(f.thumbKey),
      });
    }

    if (brandNew.length > 0) {
      setTasks((prev) => [...prev, ...brandNew]);
      await enqueueBatchWithGuardRef.current(brandNew, { isNewDrop: true });
    } else if (existingIdle.length > 0) {
      await enqueueBatchWithGuardRef.current(existingIdle, { isNewDrop: false });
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
      if (scanned.length === 0 || isRestoringRef.current) return;
      const gen = sessionGenRef.current;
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
        const animationKind = await detectWebFileAnimation(file, format);
        if (sessionGenRef.current !== gen || isRestoringRef.current) {
          if (thumbnailUrl?.startsWith('blob:')) URL.revokeObjectURL(thumbnailUrl);
          for (const item of brandNew) {
            if (item.thumbnailUrl?.startsWith('blob:')) {
              URL.revokeObjectURL(item.thumbnailUrl);
            }
          }
          return;
        }
        brandNew.push({
          id: nextTaskId(),
          name: file.name || `image-${Date.now()}.${format === 'jpeg' ? 'jpg' : format}`,
          file,
          relativePath,
          originalSize: file.size,
          inputFormat: format,
          animationKind: animationKind ?? undefined,
          status: 'pending',
          thumbnailUrl,
        });
      }

      if (brandNew.length > 0) {
        setTasks((prev) => [...prev, ...brandNew]);
        await enqueueBatchWithGuardRef.current(brandNew, { isNewDrop: true });
      } else if (existingIdle.length > 0) {
        await enqueueBatchWithGuardRef.current(existingIdle, { isNewDrop: false });
      }
    },
    []
  );

  // Native Tauri drag & drop listener
  useEffect(() => {
    if (!isDesktop) return;
    let unlisten: (() => void) | null = null;
    listenDesktopDragDrop({
      onEnter: () => {
        if (!isRestoringRef.current) setIsDragging(true);
      },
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
    queuedOverridesRef.current.clear();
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
    if (isRestoringRef.current) return;
    sessionGenRef.current += 1;
    queuedTasksRef.current = [];
    queuedOverridesRef.current.clear();
    pendingAnimatedQueueRef.current = [];
    setPendingAnimatedPrompt(null);
    stopRequestedRef.current = false;
    isQueueDrainingRef.current = false;
    pendingUpdatesRef.current.clear();
    if (flushTimerRef.current !== null) {
      window.clearTimeout(flushTimerRef.current);
      flushTimerRef.current = null;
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
    setSelectedIds(new Set());
    setSelectionMode(false);
    if (isDesktop) {
      clearDesktopSessionBackups().catch(() => {});
    }
    setFilter('all');
  }, [isDesktop]);

  const handleClearCompleted = useCallback(() => {
    if (isRestoringRef.current) return;
    const current = tasksRef.current;
    const removed = current.filter(
      (t) => t.status === 'done' || t.status === 'skipped' || t.status === 'restored'
    );
    if (removed.length === 0) return;

    const removedIds = new Set(removed.map((t) => t.id));
    const removedPaths = removed
      .map((t) => t.sourcePath)
      .filter((p): p is string => Boolean(p));
    for (const t of removed) {
      if (!isDesktop && t.thumbnailUrl?.startsWith('blob:')) {
        URL.revokeObjectURL(t.thumbnailUrl);
      }
    }
    queuedTasksRef.current = queuedTasksRef.current.filter(
      (t) => !removedIds.has(t.id)
    );
    for (const id of removedIds) queuedOverridesRef.current.delete(id);
    pruneAnimatedQueue(removedIds);
    const remainingCount = current.length - removed.length;
    setTasks((prev) => prev.filter((t) => !removedIds.has(t.id)));
    setSelectedIds((prev) => {
      const next = new Set(prev);
      for (const id of removedIds) next.delete(id);
      return next;
    });

    if (isDesktop) {
      if (remainingCount === 0) {
        clearDesktopSessionBackups().catch(() => {});
      } else if (removedPaths.length > 0) {
        dismissDesktopSessionBackups(removedPaths).catch(() => {});
      }
    }
    if (remainingCount === 0 || filter === 'done' || filter === 'skipped') {
      setFilter('all');
    }
  }, [isDesktop, filter, pruneAnimatedQueue]);

  const handleRecompressAll = useCallback(() => {
    if (isRestoringRef.current || tasks.length === 0) return;
    void enqueueBatchWithGuard(tasks, { isNewDrop: false });
  }, [tasks, enqueueBatchWithGuard]);

  const handleRetryFailed = useCallback(() => {
    if (isRestoringRef.current) return;
    const failed = tasks.filter((t) => t.status === 'error');
    if (failed.length === 0) return;
    setFilter('all');
    void enqueueBatchWithGuard(failed, { isNewDrop: false });
  }, [tasks, enqueueBatchWithGuard]);

  const handleRecompressOne = useCallback(
    (task: ImageTask) => {
      if (isRestoringRef.current) return;
      void enqueueBatchWithGuard([task], { isNewDrop: false });
    },
    [enqueueBatchWithGuard]
  );

  const handleRemoveTask = useCallback(
    (id: string) => {
      if (isRestoringRef.current) return;
      const target = tasksRef.current.find((t) => t.id === id);
      if (!target) return;
      const removedIds = new Set([id]);
      queuedTasksRef.current = queuedTasksRef.current.filter((t) => t.id !== id);
      queuedOverridesRef.current.delete(id);
      pruneAnimatedQueue(removedIds);
      const remainingCount = tasksRef.current.length - 1;
      if (!isDesktop && target.thumbnailUrl?.startsWith('blob:')) {
        URL.revokeObjectURL(target.thumbnailUrl);
      }
      setTasks((prev) => prev.filter((t) => t.id !== id));
      setSelectedIds((prev) => {
        if (!prev.has(id)) return prev;
        const next = new Set(prev);
        next.delete(id);
        return next;
      });
      if (isDesktop) {
        if (remainingCount <= 0) {
          clearDesktopSessionBackups().catch(() => {});
        } else if (target.sourcePath) {
          dismissDesktopSessionBackups([target.sourcePath]).catch(() => {});
        }
      }
    },
    [isDesktop, pruneAnimatedQueue]
  );

  const restoreTasks = useCallback(
    async (targetTasks: ImageTask[]) => {
      if (
        !isDesktop ||
        targetTasks.length === 0 ||
        isRestoringRef.current ||
        isRunningRef.current
      ) {
        return;
      }
      const eligible = targetTasks.filter((t) => t.canRestore && t.sourcePath);
      if (eligible.length === 0) return;

      const byKey = new Map<string, ImageTask>();
      const paths: string[] = [];
      for (const t of eligible) {
        if (!t.sourcePath) continue;
        const key = normalizePathKey(t.sourcePath);
        if (byKey.has(key)) continue;
        byKey.set(key, t);
        paths.push(t.sourcePath);
      }
      if (paths.length === 0) return;

      const gen = sessionGenRef.current;
      isRestoringRef.current = true;
      setIsRestoring(true);
      try {
        const results = await restoreDesktopOriginals(paths);
        if (sessionGenRef.current !== gen) return;
        const patchById = new Map<string, Partial<ImageTask>>();
        for (const res of results) {
          const task = byKey.get(normalizePathKey(res.originalPath));
          if (!task) continue;
          if (res.ok) {
            patchById.set(task.id, {
              status: 'restored',
              canRestore: false,
              outputPath: res.restoredPath || task.sourcePath,
              outputName: task.name,
              outputSize: undefined,
              outputFormat: undefined,
              outputWidth: undefined,
              outputHeight: undefined,
              elapsedMs: undefined,
              note: undefined,
              error: undefined,
            });
          } else {
            patchById.set(task.id, {
              status: 'error',
              error: res.error || 'Failed to restore original file',
            });
          }
        }

        if (patchById.size > 0) {
          setTasks((prev) =>
            prev.map((t) => {
              const p = patchById.get(t.id);
              return p ? { ...t, ...p } : t;
            })
          );
        }
      } catch (err) {
        if (sessionGenRef.current !== gen) return;
        const errMsg = err instanceof Error ? err.message : String(err);
        const failIds = new Set(Array.from(byKey.values(), (t) => t.id));
        setTasks((prev) =>
          prev.map((t) =>
            failIds.has(t.id) ? { ...t, status: 'error', error: errMsg } : t
          )
        );
      } finally {
        isRestoringRef.current = false;
        setIsRestoring(false);
      }
    },
    [isDesktop]
  );

  const handleRestoreOne = useCallback(
    (task: ImageTask) => {
      void restoreTasks([task]);
    },
    [restoreTasks]
  );

  const handleRestoreSelected = useCallback(() => {
    const targets = tasksRef.current.filter(
      (t) => selectedIds.has(t.id) && t.canRestore && t.sourcePath
    );
    if (targets.length === 0) return;
    void restoreTasks(targets);
  }, [selectedIds, restoreTasks]);

  const handleRecompressSelected = useCallback(() => {
    if (isRestoringRef.current) return;
    const targets = tasksRef.current.filter((t) => selectedIds.has(t.id));
    if (targets.length === 0) return;
    void enqueueBatchWithGuard(targets, { isNewDrop: false });
  }, [selectedIds, enqueueBatchWithGuard]);

  const handleRemoveSelected = useCallback(() => {
    if (isRestoringRef.current || selectedIds.size === 0) return;
    const removedSet = new Set(selectedIds);
    const removedTasks = tasksRef.current.filter((t) => removedSet.has(t.id));
    if (removedTasks.length === 0) return;
    const removedPaths = removedTasks
      .map((t) => t.sourcePath)
      .filter((p): p is string => Boolean(p));
    queuedTasksRef.current = queuedTasksRef.current.filter(
      (t) => !removedSet.has(t.id)
    );
    for (const id of removedSet) queuedOverridesRef.current.delete(id);
    pruneAnimatedQueue(removedSet);
    const remainingCount = tasksRef.current.length - removedTasks.length;
    setTasks((prev) => {
      if (!isDesktop) {
        for (const t of prev) {
          if (removedSet.has(t.id) && t.thumbnailUrl?.startsWith('blob:')) {
            URL.revokeObjectURL(t.thumbnailUrl);
          }
        }
      }
      return prev.filter((t) => !removedSet.has(t.id));
    });
    setSelectedIds(new Set());
    if (isDesktop) {
      if (remainingCount <= 0) {
        clearDesktopSessionBackups().catch(() => {});
      } else if (removedPaths.length > 0) {
        dismissDesktopSessionBackups(removedPaths).catch(() => {});
      }
    }
  }, [isDesktop, selectedIds, pruneAnimatedQueue]);

  const toggleSelectionMode = useCallback(() => {
    setSelectionMode((prev) => {
      if (prev) {
        setSelectedIds(new Set());
        lastClickedIdRef.current = null;
      }
      return !prev;
    });
  }, []);

  const exitSelectionMode = useCallback(() => {
    setSelectionMode(false);
    setSelectedIds(new Set());
    lastClickedIdRef.current = null;
  }, []);

  const clearSelection = useCallback(() => {
    setSelectedIds(new Set());
    lastClickedIdRef.current = null;
  }, []);

  const counts = useMemo(() => {
    let done = 0;
    let skipped = 0;
    let error = 0;
    let attention = 0;
    let totalIn = 0;
    let totalOut = 0;
    let unresolvedAttentionBackups = 0;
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
        if (isDesktop && t.canRestore) {
          unresolvedAttentionBackups += 1;
        }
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
      unresolvedAttentionBackups,
    };
  }, [tasks, isDesktop]);

  const filteredTasks = useMemo(() => {
    if (filter === 'all') return tasks;
    if (filter === 'attention') return tasks.filter(isAttentionTask);
    return tasks.filter((t) => t.status === filter);
  }, [tasks, filter]);

  const toggleSelectTask = useCallback(
    (id: string, shiftKey = false) => {
      if (shiftKey && lastClickedIdRef.current) {
        const list = filteredTasks;
        const fromIdx = list.findIndex((t) => t.id === lastClickedIdRef.current);
        const toIdx = list.findIndex((t) => t.id === id);
        if (fromIdx !== -1 && toIdx !== -1) {
          const [start, end] = fromIdx < toIdx ? [fromIdx, toIdx] : [toIdx, fromIdx];
          setSelectedIds((prev) => {
            const next = new Set(prev);
            for (let i = start; i <= end; i++) {
              next.add(list[i].id);
            }
            return next;
          });
          lastClickedIdRef.current = id;
          return;
        }
      }
      setSelectedIds((prev) => {
        const next = new Set(prev);
        if (next.has(id)) {
          next.delete(id);
        } else {
          next.add(id);
        }
        return next;
      });
      lastClickedIdRef.current = id;
    },
    [filteredTasks]
  );

  const toggleSelectAllFiltered = useCallback(() => {
    if (filteredTasks.length === 0) return;
    setSelectedIds((prev) => {
      const allSelected = filteredTasks.every((t) => prev.has(t.id));
      const next = new Set(prev);
      if (allSelected) {
        for (const t of filteredTasks) next.delete(t.id);
      } else {
        for (const t of filteredTasks) next.add(t.id);
      }
      return next;
    });
  }, [filteredTasks]);

  const selectAllFiltered = useCallback(() => {
    if (filteredTasks.length === 0) return;
    setSelectedIds((prev) => {
      const next = new Set(prev);
      for (const t of filteredTasks) next.add(t.id);
      return next;
    });
  }, [filteredTasks]);

  return {
    tasks,
    filteredTasks,
    filter,
    setFilter,
    counts,
    isDragging,
    isScanning,
    isRunning,
    isRestoring,
    isRunningRef,
    selectionMode,
    selectedIds,
    toggleSelectionMode,
    exitSelectionMode,
    toggleSelectTask,
    toggleSelectAllFiltered,
    selectAllFiltered,
    clearSelection,
    pendingAnimatedPrompt,
    resolveAnimatedPrompt,
    addDesktopPaths,
    addWebFiles,
    handleWebDragOver,
    handleWebDragLeave,
    handleWebDrop,
    handleStop,
    handleClearCompleted,
    handleClearList,
    handleRecompressAll,
    handleRetryFailed,
    handleRecompressOne,
    handleRecompressSelected,
    handleRestoreOne,
    handleRestoreSelected,
    handleRemoveTask,
    handleRemoveSelected,
  };
}
