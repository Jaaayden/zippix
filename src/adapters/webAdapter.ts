import { zip } from 'fflate';
import type {
  AnimationKind,
  AppSettings,
  BatchTaskOverride,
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

function isGifBytesAnimated(bytes: Uint8Array): boolean {
  if (bytes.length < 13) return false;
  const hdr = String.fromCharCode(...bytes.subarray(0, 6));
  if (hdr !== 'GIF87a' && hdr !== 'GIF89a') return false;
  let pos = 13;
  if ((bytes[10] & 0x80) !== 0) {
    pos += (1 << ((bytes[10] & 0x07) + 1)) * 3;
  }
  const skipSubBlocks = (): boolean => {
    while (pos < bytes.length) {
      const len = bytes[pos++];
      if (len === 0) return true;
      pos += len;
    }
    return false;
  };
  let frames = 0;
  while (pos < bytes.length) {
    const tag = bytes[pos++];
    if (tag === 0x2c) {
      frames += 1;
      if (frames >= 2) return true;
      if (pos + 9 > bytes.length) return false;
      const packed = bytes[pos + 8];
      pos += 9;
      if ((packed & 0x80) !== 0) {
        pos += (1 << ((packed & 0x07) + 1)) * 3;
      }
      if (pos >= bytes.length) return false;
      pos += 1; // LZW min code size
      if (!skipSubBlocks()) return false;
    } else if (tag === 0x21) {
      if (pos >= bytes.length) return false;
      pos += 1; // ext label
      if (!skipSubBlocks()) return false;
    } else {
      break;
    }
  }
  return false;
}

function isWebpBytesAnimated(bytes: Uint8Array): boolean {
  if (bytes.length < 12) return false;
  if (
    String.fromCharCode(bytes[0], bytes[1], bytes[2], bytes[3]) !== 'RIFF' ||
    String.fromCharCode(bytes[8], bytes[9], bytes[10], bytes[11]) !== 'WEBP'
  ) {
    return false;
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let off = 12;
  while (off + 8 <= bytes.length) {
    const tag = String.fromCharCode(bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]);
    const len = view.getUint32(off + 4, true);
    const start = off + 8;
    if (tag === 'VP8X' && start < bytes.length && (bytes[start] & (1 << 1)) !== 0) {
      return true;
    }
    if (tag === 'ANIM' || tag === 'ANMF') return true;
    const next = start + len + (len & 1);
    if (next <= off) break;
    off = next;
  }
  return false;
}

const MAX_PNG_CHUNKS = 4096;

async function isPngFileAnimated(file: File): Promise<boolean> {
  if (file.size < 8) return false;
  const sig = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
  const prefix = new Uint8Array(
    await file.slice(0, Math.min(file.size, 65536)).arrayBuffer()
  );
  if (prefix.length < 8) return false;
  for (let i = 0; i < 8; i++) if (prefix[i] !== sig[i]) return false;

  const prefixView = new DataView(prefix.buffer, prefix.byteOffset, prefix.byteLength);
  let off = 8;
  for (let i = 0; i < MAX_PNG_CHUNKS && off + 8 <= file.size; i++) {
    let len: number;
    let tag: string;
    if (off + 8 <= prefix.length) {
      len = prefixView.getUint32(off, false);
      tag = String.fromCharCode(
        prefix[off + 4],
        prefix[off + 5],
        prefix[off + 6],
        prefix[off + 7]
      );
    } else {
      const hdr = new Uint8Array(await file.slice(off, off + 8).arrayBuffer());
      if (hdr.length < 8) return false;
      const hdrView = new DataView(hdr.buffer, hdr.byteOffset, hdr.byteLength);
      len = hdrView.getUint32(0, false);
      tag = String.fromCharCode(hdr[4], hdr[5], hdr[6], hdr[7]);
    }
    const start = off + 8;
    if (tag === 'acTL' && len === 8) {
      if (start + 4 > file.size) return false;
      if (start + 4 <= prefix.length) {
        return prefixView.getUint32(start, false) > 1;
      }
      const framesBuf = new Uint8Array(await file.slice(start, start + 4).arrayBuffer());
      if (framesBuf.length < 4) return false;
      const framesView = new DataView(
        framesBuf.buffer,
        framesBuf.byteOffset,
        framesBuf.byteLength
      );
      return framesView.getUint32(0, false) > 1;
    }
    if (tag === 'IDAT' || tag === 'IEND') return false;
    const next = start + len + 4;
    if (next <= off || next >= file.size) break;
    off = next;
  }
  return false;
}

function ftypHasAnyBrand(bytes: Uint8Array, targets: string[]): boolean {
  if (bytes.length < 12) return false;
  if (String.fromCharCode(bytes[4], bytes[5], bytes[6], bytes[7]) !== 'ftyp') return false;
  const major = String.fromCharCode(bytes[8], bytes[9], bytes[10], bytes[11]);
  if (targets.includes(major)) return true;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const boxLen = view.getUint32(0, false);
  const end = boxLen === 0 ? bytes.length : Math.min(boxLen, bytes.length);
  for (let i = 16; i + 4 <= end; i += 4) {
    const brand = String.fromCharCode(bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]);
    if (targets.includes(brand)) return true;
  }
  return false;
}

export async function detectWebFileAnimation(
  file: File,
  format: ImageFormat
): Promise<AnimationKind | null> {
  if (format === 'jpeg' || format === 'svg') return null;
  try {
    if (format === 'gif') {
      const slice = file.size > 4 * 1024 * 1024 ? file.slice(0, 4 * 1024 * 1024) : file;
      const bytes = new Uint8Array(await slice.arrayBuffer());
      return isGifBytesAnimated(bytes) ? 'gif' : null;
    }
    if (format === 'png') {
      return (await isPngFileAnimated(file)) ? 'apng' : null;
    }
    const prefix = new Uint8Array(await file.slice(0, 65536).arrayBuffer());
    if (format === 'webp') return isWebpBytesAnimated(prefix) ? 'webp' : null;
    if (format === 'avif') return ftypHasAnyBrand(prefix, ['avis']) ? 'avif' : null;
    if (format === 'heic') {
      return ftypHasAnyBrand(prefix, ['msf1', 'hevs', 'hevm']) ? 'heifSequence' : null;
    }
  } catch {
    return null;
  }
  return null;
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
    callbacks: WebBatchCallbacks,
    taskOverrides?: Map<string, BatchTaskOverride>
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
            const ov = taskOverrides?.get(task.id);
            const req: WorkerRequest = {
              id: task.id,
              fileName: task.name,
              buffer,
              options,
              targetFormatOverride: ov?.targetFormatOverride,
              skipResize: ov?.skipResize,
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
  const usedLower = new Set<string>();

  for (const t of tasks) {
    if (!t.outputBytes || (t.status !== 'done' && t.status !== 'skipped')) continue;
    const baseName = t.outputName || t.name;
    const dirs = extractParentDirs(t.relativePath);
    const rawZipPath = dirs.length > 0 ? `${dirs.join('/')}/${baseName}` : baseName;
    let zipPath = rawZipPath;
    if (usedLower.has(zipPath.toLowerCase())) {
      const dot = rawZipPath.lastIndexOf('.');
      const slash = rawZipPath.lastIndexOf('/');
      const hasExt = dot > slash;
      const prefix = hasExt ? rawZipPath.slice(0, dot) : rawZipPath;
      const ext = hasExt ? rawZipPath.slice(dot) : '';
      for (let idx = 1; idx < 100_000; idx++) {
        const candidate = `${prefix} (${idx})${ext}`;
        if (!usedLower.has(candidate.toLowerCase())) {
          zipPath = candidate;
          break;
        }
      }
    }
    usedLower.add(zipPath.toLowerCase());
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
