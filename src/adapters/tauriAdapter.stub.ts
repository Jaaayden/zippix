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

export function getDesktopThumbnailUrl(_thumbKey: string): string {
  return '';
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
  return {
    isDesktop: false,
    heicDecode: true,
    heicEncode: false,
    animatedWebp: false,
    cpuCount: navigator.hardwareConcurrency || 4,
    supportsDirectoryPicker: 'showDirectoryPicker' in window,
  };
}

export async function loadDesktopSettings(): Promise<AppSettings> {
  return {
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
}

export async function saveDesktopSettings(_settings: AppSettings): Promise<void> {}

export async function setDesktopWindowTitle(_title: string): Promise<void> {}

export async function scanDesktopPaths(_paths: string[]): Promise<ScannedFile[]> {
  return [];
}

export async function takeDesktopPendingOpenPaths(): Promise<string[]> {
  return [];
}

export async function listenDesktopOpenPaths(
  _onPaths: (paths: string[]) => void
): Promise<() => void> {
  return () => {};
}

export async function pickDesktopFiles(_filterName?: string): Promise<string[]> {
  return [];
}

export async function pickDesktopDirectory(): Promise<string | null> {
  return null;
}

export async function startDesktopBatch(
  _batchId: string,
  _tasks: ImageTask[],
  _options: EngineCompressOptions,
  _outputConfig: DesktopOutputConfig,
  _threads: number,
  _onEvent: (event: DesktopBatchEvent) => void,
  _taskOverrides?: Map<string, BatchTaskOverride>
): Promise<void> {}

export async function cancelDesktopBatch(_batchId: string): Promise<void> {}

export async function clearDesktopSessionBackups(): Promise<void> {}

export async function dismissDesktopSessionBackups(_paths: string[]): Promise<void> {}

export async function restoreDesktopOriginals(_paths: string[]): Promise<RestoreResult[]> {
  return [];
}

export async function confirmDesktopCloseApp(): Promise<void> {}

export async function listenDesktopCloseRequested(
  _onCount: (count: number) => void
): Promise<() => void> {
  return () => {};
}

export async function revealInFolder(_path: string): Promise<void> {}

export async function readDesktopPreview(
  _originalPath: string,
  _outputPath: string
): Promise<PreviewData> {
  return { originalUrl: '', compressedUrl: '', cleanup: () => {} };
}

export async function listenDesktopDragDrop(_callbacks: {
  onEnter: () => void;
  onLeave: () => void;
  onDrop: (paths: string[]) => void;
}): Promise<() => void> {
  return () => {};
}

export interface DesktopUpdateHandle {
  info: UpdateInfo;
  download: (onProgress: (p: UpdateProgress) => void) => Promise<void>;
  install: () => Promise<void>;
  downloadAndInstall: (onProgress: (p: UpdateProgress) => void) => Promise<void>;
  close: () => Promise<void>;
}

export async function getDesktopAppVersion(): Promise<string> {
  return APP_VERSION;
}

export async function openExternalUrl(url: string): Promise<void> {
  window.open(url, '_blank', 'noopener,noreferrer');
}

export async function checkDesktopUpdate(): Promise<DesktopUpdateHandle | null> {
  return null;
}

export async function relaunchDesktopApp(): Promise<void> {}
