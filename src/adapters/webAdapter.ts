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
  theme: 'system',
  suffix: '-zippix',
  threads: 0,
  preserveExif: false,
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
    return { ...DEFAULT_WEB_SETTINGS, ...JSON.parse(raw) };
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
    const dirEntry = entry as FileSystemDirectoryEntry;
    const reader = dirEntry.createReader();
    const out: ScannedWebFile[] = [];
    const nextPrefix = prefix ? `${prefix}/${entry.name}` : entry.name;
    // readEntries may return at most 100 items per call
    while (true) {
      const batch = await new Promise<FileSystemEntry[]>((resolve, reject) => {
        reader.readEntries(resolve, reject);
      });
      if (batch.length === 0) break;
      for (const child of batch) {
        const nested = await readEntry(child, nextPrefix);
        out.push(...nested);
      }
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
    const format = detectFormatFromName(file.name);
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
  private workers: Worker[] = [];
  private active = new Set<Worker>();
  private cancelled = false;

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

    return new Promise((resolve) => {
      let finished = 0;
      const total = tasks.length;
      if (total === 0) {
        resolve();
        return;
      }

      const cleanup = () => {
        for (const w of this.workers) {
          w.terminate();
        }
        this.workers = [];
        this.active.clear();
      };

      const maybeDone = () => {
        if (finished >= total) {
          cleanup();
          resolve();
        }
      };

      const spawnNext = (worker: Worker) => {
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
          this.active.delete(worker);
          maybeDone();
          return;
        }
        const file = task.file;
        if (!file) {
          callbacks.onFailed(task.id, '缺少原始文件数据');
          finished++;
          spawnNext(worker);
          return;
        }

        callbacks.onStarted(task.id);
        this.active.add(worker);

        file
          .arrayBuffer()
          .then((buffer) => {
            if (this.cancelled) {
              callbacks.onCancelled(task.id);
              finished++;
              maybeDone();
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
            callbacks.onFailed(task.id, err instanceof Error ? err.message : String(err));
            finished++;
            spawnNext(worker);
          });
      };

      for (let i = 0; i < poolSize; i++) {
        const worker = new Worker(
          new URL('../workers/compress.worker.ts', import.meta.url),
          { type: 'module' }
        );
        worker.onmessage = (event: MessageEvent<WorkerResponse>) => {
          const res = event.data;
          if (res.ok) {
            const outBytes = new Uint8Array(res.bytes);
            const task = tasks.find((t) => t.id === res.id);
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
          callbacks.onFailed('worker', err.message || 'Worker 执行异常');
        };
        this.workers.push(worker);
        spawnNext(worker);
      }
    });
  }

  cancel(): void {
    this.cancelled = true;
    for (const w of this.workers) {
      w.terminate();
    }
    this.workers = [];
    this.active.clear();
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

export async function downloadAllAsZip(tasks: ImageTask[]): Promise<void> {
  const files: Record<string, Uint8Array> = {};
  const used = new Map<string, number>();

  for (const t of tasks) {
    if (!t.outputBytes || (t.status !== 'done' && t.status !== 'skipped')) continue;
    let name = t.outputName || t.name;
    const count = used.get(name) ?? 0;
    if (count > 0) {
      const dot = name.lastIndexOf('.');
      name = dot > 0 ? `${name.slice(0, dot)} (${count})${name.slice(dot)}` : `${name} (${count})`;
    }
    used.set(t.outputName || t.name, count + 1);
    files[name] = t.outputBytes;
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
  bytes: Uint8Array
): Promise<void> {
  const fh = await dirHandle.getFileHandle(fileName, { create: true });
  const writable = await fh.createWritable();
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  await writable.write(copy);
  await writable.close();
}
