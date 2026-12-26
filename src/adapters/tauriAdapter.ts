import { getVersion } from '@tauri-apps/api/app';
import { Channel, convertFileSrc, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { open } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import { relaunch } from '@tauri-apps/plugin-process';
import { check, type DownloadEvent } from '@tauri-apps/plugin-updater';
import { APP_VERSION } from './index';
import type {
  AnimationKind,
  AppSettings,
  BatchTaskOverride,
  EngineCompressOptions,
  ImageFormat,
  ImageTask,
  PlatformCapabilities,
  PreviewData,
  RestoreResult,
  SaveMode,
  UpdateInfo,
  UpdateProgress,
} from '../types';

export interface ScannedFile {
  path: string;
  name: string;
  relativePath: string | null;
  size: number;
  format: ImageFormat;
  thumbKey: string;
  animationKind: AnimationKind | null;
}

export function getDesktopThumbnailUrl(thumbKey: string): string {
  return convertFileSrc(thumbKey, 'zippixthumb');
}

export type DesktopBatchEvent =
  | { event: 'started'; data: { id: string } }
  | {
      event: 'completed';
      data: {
        id: string;
        outputPath: string;
        outputName: string;
        outputSize: number;
        outputFormat: ImageFormat;
        originalWidth: number;
        originalHeight: number;
        outputWidth: number;
        outputHeight: number;
        elapsedMs: number;
        skippedNoSavings: boolean;
        canRestore: boolean;
        note: string | null;
      };
    }
  | { event: 'failed'; data: { id: string; error: string } }
  | { event: 'cancelled'; data: { id: string } }
  | { event: 'finished'; data: { batchId: string } };

export interface DesktopOutputConfig {
  mode: SaveMode;
  customDir: string | null;
  suffix: string;
}

export async function getDesktopCapabilities(): Promise<PlatformCapabilities> {
  const caps = await invoke<{
    heicDecode: boolean;
    heicEncode: boolean;
    animatedWebp: boolean;
    cpuCount: number;
  }>('get_capabilities');
  return {
    isDesktop: true,
    heicDecode: caps.heicDecode,
    heicEncode: caps.heicEncode,
    animatedWebp: caps.animatedWebp,
    cpuCount: caps.cpuCount,
    supportsDirectoryPicker: true,
  };
}

export async function loadDesktopSettings(): Promise<AppSettings> {
  return invoke<AppSettings>('load_settings');
}

export async function saveDesktopSettings(settings: AppSettings): Promise<void> {
  await invoke('save_settings', { settings });
}

export async function setDesktopWindowTitle(title: string): Promise<void> {
  try {
    await getCurrentWindow().setTitle(title);
  } catch {
    // ignore if window unavailable
  }
}

export async function scanDesktopPaths(paths: string[]): Promise<ScannedFile[]> {
  return invoke<ScannedFile[]>('scan_paths', { paths });
}

export async function takeDesktopPendingOpenPaths(): Promise<string[]> {
  try {
    return await invoke<string[]>('take_pending_open_paths');
  } catch {
    return [];
  }
}

export async function listenDesktopOpenPaths(
  onPaths: (paths: string[]) => void
): Promise<() => void> {
  return listen<string[]>('zippix://open-paths', (event) => {
    if (Array.isArray(event.payload) && event.payload.length > 0) {
      onPaths(event.payload);
    }
  });
}

export async function pickDesktopFiles(filterName = 'Images'): Promise<string[]> {
  const selected = await open({
    multiple: true,
    directory: false,
    filters: [
      {
        name: filterName,
        extensions: ['jpg', 'jpeg', 'png', 'gif', 'svg', 'webp', 'avif', 'heic', 'heif'],
      },
    ],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickDesktopDirectory(): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: true,
  });
  return typeof selected === 'string' ? selected : null;
}

export async function startDesktopBatch(
  batchId: string,
  tasks: ImageTask[],
  options: EngineCompressOptions,
  outputConfig: DesktopOutputConfig,
  threads: number,
  onEvent: (event: DesktopBatchEvent) => void,
  taskOverrides?: Map<string, BatchTaskOverride>
): Promise<void> {
  const channel = new Channel<DesktopBatchEvent>();
  channel.onmessage = onEvent;

  await invoke('compress_batch', {
    batchId,
    tasks: tasks.map((t) => {
      const ov = taskOverrides?.get(t.id);
      return {
        id: t.id,
        path: t.sourcePath!,
        name: t.name,
        relativePath: t.relativePath ?? null,
        targetFormatOverride: ov?.targetFormatOverride ?? null,
        skipResize: Boolean(ov?.skipResize),
      };
    }),
    options,
    outputConfig,
    threads,
    onEvent: channel,
  });
}

export async function cancelDesktopBatch(batchId: string): Promise<void> {
  await invoke('cancel_batch', { batchId });
}

export async function clearDesktopSessionBackups(): Promise<void> {
  await invoke('clear_session_backups');
}

export async function dismissDesktopSessionBackups(paths: string[]): Promise<void> {
  if (paths.length === 0) return;
  await invoke('dismiss_session_backups', { paths });
}

export async function restoreDesktopOriginals(paths: string[]): Promise<RestoreResult[]> {
  return invoke<RestoreResult[]>('restore_originals', { paths });
}

export async function confirmDesktopCloseApp(): Promise<void> {
  await invoke('confirm_close_app');
}

export async function listenDesktopCloseRequested(
  onCount: (count: number) => void
): Promise<() => void> {
  return listen<number>('zippix://close-requested-with-attention', (event) => {
    if (typeof event.payload === 'number' && event.payload > 0) {
      onCount(event.payload);
    }
  });
}

export async function revealInFolder(path: string): Promise<void> {
  await invoke('reveal_in_folder', { path });
}

export async function readDesktopPreview(
  originalPath: string,
  outputPath: string
): Promise<PreviewData> {
  const res = await invoke<{ originalDataUrl: string; compressedDataUrl: string }>(
    'read_preview_data',
    { originalPath, outputPath }
  );
  return {
    originalUrl: res.originalDataUrl,
    compressedUrl: res.compressedDataUrl,
    cleanup: () => {},
  };
}

export async function listenDesktopDragDrop(callbacks: {
  onEnter: () => void;
  onLeave: () => void;
  onDrop: (paths: string[]) => void;
}): Promise<() => void> {
  const webview = getCurrentWebview();
  return webview.onDragDropEvent((event) => {
    if (event.payload.type === 'enter' || event.payload.type === 'over') {
      callbacks.onEnter();
    } else if (event.payload.type === 'leave') {
      callbacks.onLeave();
    } else if (event.payload.type === 'drop') {
      callbacks.onLeave();
      if (event.payload.paths.length > 0) {
        callbacks.onDrop(event.payload.paths);
      }
    }
  });
}

export interface DesktopUpdateHandle {
  info: UpdateInfo;
  download: (onProgress: (p: UpdateProgress) => void) => Promise<void>;
  install: () => Promise<void>;
  downloadAndInstall: (onProgress: (p: UpdateProgress) => void) => Promise<void>;
  close: () => Promise<void>;
}

function createProgressMapper(onProgress: (p: UpdateProgress) => void) {
  let downloaded = 0;
  let total: number | null = null;
  return (event: DownloadEvent) => {
    if (event.event === 'Started') {
      downloaded = 0;
      total =
        typeof event.data.contentLength === 'number' && event.data.contentLength > 0
          ? event.data.contentLength
          : null;
      onProgress({ downloaded, total, percent: total ? 0 : null });
    } else if (event.event === 'Progress') {
      downloaded += event.data.chunkLength;
      const percent = total ? Math.min(100, Math.round((downloaded / total) * 100)) : null;
      onProgress({ downloaded, total, percent });
    } else if (event.event === 'Finished') {
      const finalTotal = total ?? downloaded;
      onProgress({ downloaded: finalTotal, total: finalTotal, percent: 100 });
    }
  };
}

export async function getDesktopAppVersion(): Promise<string> {
  try {
    return await getVersion();
  } catch {
    return APP_VERSION;
  }
}

export async function openExternalUrl(url: string): Promise<void> {
  await openUrl(url);
}

export async function checkDesktopUpdate(): Promise<DesktopUpdateHandle | null> {
  const update = await check();
  if (!update) return null;

  const info: UpdateInfo = {
    version: update.version,
    currentVersion: update.currentVersion,
    date: update.date,
    body: update.body,
  };

  return {
    info,
    download: async (onProgress) => {
      await update.download(createProgressMapper(onProgress));
    },
    install: async () => {
      await update.install();
    },
    downloadAndInstall: async (onProgress) => {
      await update.downloadAndInstall(createProgressMapper(onProgress));
    },
    close: async () => {
      await update.close();
    },
  };
}

export async function relaunchDesktopApp(): Promise<void> {
  await relaunch();
}
