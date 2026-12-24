import { zip } from 'fflate';
import type {
  AppSettings,
  EngineCompressOptions,
  ImageFormat,
  ImageTask,
  PlatformCapabilities,
} from '../types';
import {
  buildOutputFileName,
  detectFormatFromName,
  formatToMime,
} from '../utils/format';
import type { WorkerRequest, WorkerResponse } from '../workers/compress.worker';

export interface ScannedWebFile {
  file: File;
  relativePath?: string;
  format: ImageFormat;
}

const DEFAULT_WEB_SETTINGS: AppSettings = {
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

const SETTINGS_KEY = 'zippix_web_settings_v1';

export function getWebCapabilities(): PlatformCapabilities {
  const cpuCount = navigator.hardwareConcurrency || 4;
  return {
    isDesktop: false,
    heicDecode: true, // lazy-loaded via libheif-js in worker
    heicEncode: false,
    animatedWebp: false,
    cpuCount,
    supportsDirectoryPicker: 'showDirectoryPicker' in window,
  };
}

export function loadWebSettings(): AppSettings {
  try {
    const raw = localStorage.getItem(SETTINGS_KEY);
    if (!raw) return { ...DEFAULT_WEB_SETTINGS };
    const parsed = JSON.parse(raw) as Partial<AppSettings>;
    return {
      ...DEFAULT_WEB_SETTINGS,
      ...parsed,
      lang: parsed.lang === 'zh-CN' ? 'zh-CN' : 'en',
      preserveIcc: parsed.preserveIcc ?? true,
    };
  } catch {
    return { ...DEFAULT_WEB_SETTINGS };
  }
}

export function saveWebSettings(settings: AppSettings): void {
  try {
    localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
  } catch {
    // ignore storage quota errors
  }
}

const SKIPPED_DIRS = new Set(['node_modules', 'target', '__MACOSX', '__pycache__']);

function shouldSkipDir(name: string): boolean {
  return name.startsWith('.') || SKIPPED_DIRS.has(name);
}

async function readEntry(
  entry: FileSystemEntry,
  prefix = ''
): Promise<ScannedWebFile[]> {
  if (entry.isFile) {
    const fileEntry = entry as FileSystemFileEntry;
    const file = await new Promise<File>((resolve, reject) => {
      fileEntry.file(resolve, reject);
    });
    const format = detectFormatFromName(file.name);
    if (!format) return [];
    return [
      {
        file,
        relativePath: prefix ? `${prefix}/${file.name}` : undefined,
        format,
      },
    ];
  }

  if (entry.isDirectory) {
    if (prefix && shouldSkipDir(entry.name)) {
      return [];
    }
    const dirEntry = entry as FileSystemDirectoryEntry;
    const reader = dirEntry.createReader();
    const children: FileSystemEntry[] = [];
    const nextPrefix = prefix ? `${prefix}/${entry.name}` : entry.name;
    while (true) {
      const batch = await new Promise<FileSystemEntry[]>((resolve, reject) => {
        reader.readEntries(resolve, reject);
      });
      if (batch.length === 0) break;
      children.push(...batch);
    }
    children.sort((a, b) => a.name.localeCompare(b.name));
    const out: ScannedWebFile[] = [];
    for (const child of children) {
      const nested = await readEntry(child, nextPrefix);
      out.push(...nested);
    }
    return out;
  }

  return [];
}

export async function scanWebDrop(dataTransfer: DataTransfer): Promise<ScannedWebFile[]> {
  const items = Array.from(dataTransfer.items ?? []);
  const entries = items
    .map((item) => item.webkitGetAsEntry?.())
    .filter((e): e is FileSystemEntry => e != null);

  if (entries.length > 0) {
    const results: ScannedWebFile[] = [];
    for (const entry of entries) {
      results.push(...(await readEntry(entry)));
    }
    return results;
  }

  const out: ScannedWebFile[] = [];
  for (const file of Array.from(dataTransfer.files)) {
    const format = detectFormatFromName(file.name);
    if (format) {
      out.push({ file, format });
    }
  }
  return out;
}

export function scanWebFiles(files: FileList | File[]): ScannedWebFile[] {
  const out: ScannedWebFile[] = [];
  for (const file of Array.from(files)) {
    const format =
      detectFormatFromName(file.name) ??
      (file.type === 'image/png'
        ? 'png'
        : file.type === 'image/jpeg'
          ? 'jpeg'
          : file.type === 'image/webp'
            ? 'webp'
            : file.type === 'image/gif'
              ? 'gif'
              : file.type === 'image/svg+xml'
                ? 'svg'
                : file.type === 'image/avif'
                  ? 'avif'
                  : file.type === 'image/heic' || file.type === 'image/heif'
                    ? 'heic'
                    : null);
    if (format) {
      out.push({ file, format });
    }
  }
  return out;
}

export interface WebBatchCallbacks {
  onStarted: (id: string) => void;
  onCompleted: (
    id: string,
    payload: {
      outputBytes: Uint8Array;
      outputName: string;
      outputFormat: ImageFormat;
      outputSize: number;
      originalWidth: number;
      originalHeight: number;
      outputWidth: number;
      outputHeight: number;
      skippedNoSavings: boolean;
      note: string | null;
      elapsedMs: number;
    }
  ) => void;
  onFailed: (id: string, error: string) => void;
  onCancelled: (id: string) => void;
}

class WebWorkerPool {
  private pool: Worker[] = [];
  private workerTaskMap = new Map<Worker, string>();
  private cancelled = false;
  private activeResolve: (() => void) | null = null;
  private activeQueue: ImageTask[] = [];
  private activeCallbacks: WebBatchCallbacks | null = null;

  private ensureWorker(index: number): Worker {
    if (!this.pool[index]) {
      this.pool[index] = new Worker(
        new URL('../workers/compress.worker.ts', import.meta.url),
        { type: 'module' }
      );
    }
    return this.pool[index];
  }

  private detachHandlers(): void {
    for (const w of this.pool) {
      if (w) {
        w.onmessage = null;
        w.onerror = null;
      }
    }
    this.workerTaskMap.clear();
  }

  run(
    tasks: ImageTask[],
    options: EngineCompressOptions,
    suffix: string,
    maxWorkers: number,
    callbacks: WebBatchCallbacks
  ): Promise<void> {
    this.cancelled = false;
    const poolSize = Math.max(1, Math.min(maxWorkers, tasks.length, 6));
    const queue = [...tasks];
    const taskById = new Map(tasks.map((t) => [t.id, t]));
    this.activeQueue = queue;
    this.activeCallbacks = callbacks;

    return new Promise((resolve) => {
      let finished = 0;
      let settled = false;
      const total = tasks.length;
      if (total === 0) {
        this.activeQueue = [];
        this.activeCallbacks = null;
        resolve();
        return;
      }

      const finishBatch = () => {
        if (settled) return;
        settled = true;
        this.detachHandlers();
        this.activeResolve = null;
        this.activeQueue = [];
        this.activeCallbacks = null;
        resolve();
      };
      this.activeResolve = finishBatch;

      const maybeDone = () => {
        if (finished >= total) {
          finishBatch();
        }
      };

      const spawnNext = (worker: Worker) => {
        if (settled) return;
        if (this.cancelled) {
          while (queue.length > 0) {
            const t = queue.shift()!;
            callbacks.onCancelled(t.id);
            finished++;
          }
          maybeDone();
          return;
        }
        const task = queue.shift();
        if (!task) {
          this.workerTaskMap.delete(worker);
          maybeDone();
          return;
        }
        const file = task.file;
        if (!file) {
          callbacks.onFailed(task.id, 'Missing original file data');
          finished++;
          spawnNext(worker);
          return;
        }

        this.workerTaskMap.set(worker, task.id);
        callbacks.onStarted(task.id);

        file
          .arrayBuffer()
          .then((buffer) => {
            if (settled || this.cancelled) {
              if (!settled) {
                callbacks.onCancelled(task.id);
                finished++;
                maybeDone();
              }
              return;
            }
            const req: WorkerRequest = {
              id: task.id,
              fileName: task.name,
              buffer,
              options,
            };
            worker.postMessage(req, [buffer]);
          })
          .catch((err) => {
            if (settled) return;
            this.workerTaskMap.delete(worker);
            callbacks.onFailed(task.id, err instanceof Error ? err.message : String(err));
            finished++;
            spawnNext(worker);
          });
      };

      const attachHandlers = (worker: Worker, slot: number) => {
        worker.onmessage = (event: MessageEvent<WorkerResponse>) => {
          if (settled) return;
          const res = event.data;
          this.workerTaskMap.delete(worker);
          if (res.ok) {
            const outBytes = new Uint8Array(res.bytes);
            const task = taskById.get(res.id);
            const outputName = buildOutputFileName(
              task?.name ?? 'image',
              suffix,
              res.outputFormat,
              false
            );
            callbacks.onCompleted(res.id, {
              outputBytes: outBytes,
              outputName,
              outputFormat: res.outputFormat,
              outputSize: outBytes.byteLength,
              originalWidth: res.originalWidth,
              originalHeight: res.originalHeight,
              outputWidth: res.outputWidth,
              outputHeight: res.outputHeight,
              skippedNoSavings: res.skippedNoSavings,
              note: res.note,
              elapsedMs: res.elapsedMs,
            });
          } else {
            callbacks.onFailed(res.id, res.error);
          }
          finished++;
          spawnNext(worker);
        };
        worker.onerror = (err) => {
          if (settled) return;
          const failedTaskId = this.workerTaskMap.get(worker);
          this.workerTaskMap.delete(worker);
          worker.terminate();
          const replacement = new Worker(
            new URL('../workers/compress.worker.ts', import.meta.url),
            { type: 'module' }
          );
          this.pool[slot] = replacement;
          attachHandlers(replacement, slot);
          if (failedTaskId) {
            callbacks.onFailed(failedTaskId, err.message || 'Worker execution failed');
            finished++;
          }
          spawnNext(replacement);
        };
      };

      for (let i = 0; i < poolSize; i++) {
        const worker = this.ensureWorker(i);
        attachHandlers(worker, i);
        spawnNext(worker);
      }
    });
  }

  cancel(): void {
    this.cancelled = true;
    const cbs = this.activeCallbacks;
    if (cbs) {
      for (const taskId of this.workerTaskMap.values()) {
        cbs.onCancelled(taskId);
      }
      while (this.activeQueue.length > 0) {
        const t = this.activeQueue.shift()!;
        cbs.onCancelled(t.id);
      }
    }
    this.workerTaskMap.clear();
    for (const w of this.pool) {
      w?.terminate();
    }
    this.pool = [];
    const resolve = this.activeResolve;
    this.activeResolve = null;
    this.activeCallbacks = null;
    resolve?.();
  }
}

export const webWorkerPool = new WebWorkerPool();

export function downloadBlob(bytes: Uint8Array, fileName: string, format: ImageFormat): void {
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  const blob = new Blob([copy], { type: formatToMime(format) });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = fileName;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function extractParentDirs(relativePath?: string): string[] {
  if (!relativePath) return [];
  const normalized = relativePath.replace(/\\/g, '/');
  const lastSlash = normalized.lastIndexOf('/');
  if (lastSlash <= 0) return [];
  return normalized
    .slice(0, lastSlash)
    .split('/')
    .filter((seg) => seg.length > 0 && seg !== '.' && seg !== '..');
}

export async function downloadAllAsZip(tasks: ImageTask[]): Promise<void> {
  const files: Record<string, Uint8Array> = {};
  const used = new Map<string, number>();

  for (const t of tasks) {
    if (!t.outputBytes || (t.status !== 'done' && t.status !== 'skipped')) continue;
    const baseName = t.outputName || t.name;
    const dirs = extractParentDirs(t.relativePath);
    const rawZipPath = dirs.length > 0 ? `${dirs.join('/')}/${baseName}` : baseName;
    let zipPath = rawZipPath;
    const count = used.get(rawZipPath) ?? 0;
    if (count > 0) {
      const dot = rawZipPath.lastIndexOf('.');
      const slash = rawZipPath.lastIndexOf('/');
      zipPath =
        dot > slash
          ? `${rawZipPath.slice(0, dot)} (${count})${rawZipPath.slice(dot)}`
          : `${rawZipPath} (${count})`;
    }
    used.set(rawZipPath, count + 1);
    files[zipPath] = t.outputBytes;
  }

  if (Object.keys(files).length === 0) return;

  const zipped = await new Promise<Uint8Array>((resolve, reject) => {
    zip(files, { level: 0 }, (err, data) => {
      if (err) reject(err);
      else resolve(data);
    });
  });

  const copy = new Uint8Array(zipped.byteLength);
  copy.set(zipped);
  const blob = new Blob([copy], { type: 'application/zip' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = `zippix-compressed-${Date.now()}.zip`;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export async function pickWebDirectory(): Promise<FileSystemDirectoryHandle | null> {
  const win = window as unknown as {
    showDirectoryPicker?: () => Promise<FileSystemDirectoryHandle>;
  };
  if (!win.showDirectoryPicker) return null;
  try {
    return await win.showDirectoryPicker();
  } catch {
    return null;
  }
}

export async function writeFileToDirectory(
  dirHandle: FileSystemDirectoryHandle,
  fileName: string,
  bytes: Uint8Array,
  relativePath?: string
): Promise<void> {
  let targetDir = dirHandle;
  const dirs = extractParentDirs(relativePath);
  for (const seg of dirs) {
    targetDir = await targetDir.getDirectoryHandle(seg, { create: true });
  }
  const fh = await targetDir.getFileHandle(fileName, { create: true });
  const writable = await fh.createWritable();
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  await writable.write(copy);
  await writable.close();
}
