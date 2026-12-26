export type Language = 'en' | 'zh-CN';

export type TaskFilter = 'all' | 'done' | 'skipped' | 'attention' | 'error';

export type ImageFormat =
  | 'jpeg'
  | 'png'
  | 'webp'
  | 'avif'
  | 'gif'
  | 'svg'
  | 'heic';

export type TargetFormat =
  | 'original'
  | 'webp'
  | 'avif'
  | 'png'
  | 'jpeg'
  | 'heic';

export type ResizeMode = 'contain' | 'stretch' | 'crop';

export type CompressionKind = 'strength' | 'targetSize';

export type SaveMode = 'originalDir' | 'overwrite' | 'customDir';

export type WebSaveMode = 'download' | 'directory';

export type ThemeMode = 'light' | 'dark' | 'system';

export interface CompressSettings {
  width: string;
  height: string;
  keepAspectRatio: boolean;
  resizeMode: 'stretch' | 'crop';
  compressionKind: CompressionKind;
  strength: number; // 0..10
  targetSizeValue: number;
  targetSizeUnit: 'KB' | 'MB';
  targetFormat: TargetFormat;
  saveMode: SaveMode;
  customDir: string;
  webSaveMode: WebSaveMode;
}

export interface AppSettings {
  lang: Language;
  theme: ThemeMode;
  suffix: string;
  threads: number; // 0 = auto
  preserveExif: boolean;
  preserveIcc: boolean;
  autoCheckUpdate: boolean;
  autoDownloadUpdate: boolean;
  skippedVersion: string | null;
  compressSettings?: Partial<CompressSettings>;
}

export type UpdateStatus =
  | 'idle'
  | 'checking'
  | 'up-to-date'
  | 'available'
  | 'downloading'
  | 'ready'
  | 'installing'
  | 'error';

export interface UpdateInfo {
  version: string;
  currentVersion: string;
  date?: string;
  body?: string;
}

export interface UpdateProgress {
  downloaded: number;
  total: number | null;
  percent: number | null;
}

export interface UpdateState {
  status: UpdateStatus;
  info: UpdateInfo | null;
  progress: UpdateProgress | null;
  error: string | null;
  lastCheckedAt: number | null;
}

export interface PlatformCapabilities {
  isDesktop: boolean;
  heicDecode: boolean;
  heicEncode: boolean;
  animatedWebp: boolean;
  cpuCount: number;
  supportsDirectoryPicker: boolean;
}

export type AnimationKind = 'gif' | 'webp' | 'apng' | 'avif' | 'heifSequence';

export type TaskStatus =
  | 'pending'
  | 'processing'
  | 'done'
  | 'skipped'
  | 'error'
  | 'cancelled'
  | 'restored';

export interface ImageTask {
  id: string;
  name: string;
  sourcePath?: string; // Desktop path
  relativePath?: string;
  file?: File; // Web File object
  originalSize: number;
  inputFormat: ImageFormat;
  animationKind?: AnimationKind;
  canRestore?: boolean;
  status: TaskStatus;
  outputSize?: number;
  outputFormat?: ImageFormat;
  outputPath?: string; // Desktop saved path
  outputBytes?: Uint8Array; // Web compressed bytes
  outputName?: string;
  originalWidth?: number;
  originalHeight?: number;
  outputWidth?: number;
  outputHeight?: number;
  elapsedMs?: number;
  note?: string;
  error?: string;
  thumbnailUrl?: string;
}

export interface BatchTaskOverride {
  targetFormatOverride?: TargetFormat;
  skipResize?: boolean;
}

export interface RestoreResult {
  originalPath: string;
  ok: boolean;
  restoredPath?: string | null;
  removedOutputPath?: string | null;
  error?: string | null;
}

export interface EngineCompressOptions {
  resize: {
    width: number | null;
    height: number | null;
    keepAspectRatio: boolean;
    mode: ResizeMode;
  };
  mode:
    | { kind: 'strength'; value: number }
    | { kind: 'targetSize'; maxBytes: number };
  targetFormat: TargetFormat;
  preserveExif: boolean;
  preserveIcc: boolean;
}

export interface PreviewData {
  originalUrl: string;
  compressedUrl: string;
  cleanup: () => void;
}
