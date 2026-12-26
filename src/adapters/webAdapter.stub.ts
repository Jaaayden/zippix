import type {
  AnimationKind,
  AppSettings,
  BatchTaskOverride,
  EngineCompressOptions,
  ImageFormat,
  ImageTask,
  PlatformCapabilities,
} from '../types';

export interface ScannedWebFile {
  file: File;
  relativePath?: string;
  format: ImageFormat;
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

export function getWebCapabilities(): PlatformCapabilities {
  return {
    isDesktop: true,
    heicDecode: true,
    heicEncode: true,
    animatedWebp: false,
    cpuCount: navigator.hardwareConcurrency || 4,
    supportsDirectoryPicker: true,
  };
}

export function loadWebSettings(): AppSettings {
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

export function saveWebSettings(_settings: AppSettings): void {}

export async function scanWebDrop(_dataTransfer: DataTransfer): Promise<ScannedWebFile[]> {
  return [];
}

export function scanWebFiles(_files: FileList | File[]): ScannedWebFile[] {
  return [];
}

export async function detectWebFileAnimation(
  _file: File,
  _format: ImageFormat
): Promise<AnimationKind | null> {
  return null;
}

export const webWorkerPool = {
  run: async (
    _tasks: ImageTask[],
    _options: EngineCompressOptions,
    _suffix: string,
    _maxWorkers: number,
    _callbacks: WebBatchCallbacks,
    _taskOverrides?: Map<string, BatchTaskOverride>
  ): Promise<void> => {},
  cancel: (): void => {},
};

export function downloadBlob(
  _bytes: Uint8Array,
  _fileName: string,
  _format: ImageFormat
): void {}

export async function downloadAllAsZip(_tasks: ImageTask[]): Promise<void> {}

export async function pickWebDirectory(): Promise<FileSystemDirectoryHandle | null> {
  return null;
}

export async function writeFileToDirectory(
  _dirHandle: FileSystemDirectoryHandle,
  _fileName: string,
  _bytes: Uint8Array,
  _relativePath?: string
): Promise<void> {}
