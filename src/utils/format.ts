import type {
  CompressSettings,
  EngineCompressOptions,
  ImageFormat,
  TargetFormat,
} from '../types';

export const SUPPORTED_EXTENSIONS = new Set([
  'jpg',
  'jpeg',
  'png',
  'gif',
  'svg',
  'webp',
  'avif',
  'heic',
  'heif',
]);

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb >= 100 ? kb.toFixed(0) : kb.toFixed(1)} KB`;
  const mb = kb / 1024;
  if (mb < 1024) return `${mb >= 100 ? mb.toFixed(1) : mb.toFixed(2)} MB`;
  return `${(mb / 1024).toFixed(2)} GB`;
}

export function formatRatio(original: number, compressed: number): {
  label: string;
  saved: boolean;
} {
  if (original <= 0) return { label: '0%', saved: false };
  const diff = original - compressed;
  const pct = (diff / original) * 100;
  if (diff > 0) {
    return { label: `-${pct >= 10 ? pct.toFixed(0) : pct.toFixed(1)}%`, saved: true };
  }
  if (diff === 0) {
    return { label: '0%', saved: false };
  }
  return { label: `+${Math.abs(pct).toFixed(1)}%`, saved: false };
}

export function formatLabel(fmt: ImageFormat | TargetFormat): string {
  switch (fmt) {
    case 'original':
      return '原格式';
    case 'jpeg':
      return 'JPG';
    case 'png':
      return 'PNG';
    case 'webp':
      return 'WebP';
    case 'avif':
      return 'AVIF';
    case 'gif':
      return 'GIF';
    case 'svg':
      return 'SVG';
    case 'heic':
      return 'HEIC';
  }
}

export function formatToExt(fmt: ImageFormat): string {
  return fmt === 'jpeg' ? 'jpg' : fmt;
}

export function formatToMime(fmt: ImageFormat): string {
  switch (fmt) {
    case 'jpeg':
      return 'image/jpeg';
    case 'png':
      return 'image/png';
    case 'webp':
      return 'image/webp';
    case 'avif':
      return 'image/avif';
    case 'gif':
      return 'image/gif';
    case 'svg':
      return 'image/svg+xml';
    case 'heic':
      return 'image/heic';
  }
}

export function detectFormatFromName(name: string): ImageFormat | null {
  const ext = name.split('.').pop()?.toLowerCase() ?? '';
  switch (ext) {
    case 'jpg':
    case 'jpeg':
      return 'jpeg';
    case 'png':
      return 'png';
    case 'webp':
      return 'webp';
    case 'avif':
      return 'avif';
    case 'gif':
      return 'gif';
    case 'svg':
      return 'svg';
    case 'heic':
    case 'heif':
      return 'heic';
    default:
      return null;
  }
}

export function buildOutputFileName(
  originalName: string,
  suffix: string,
  outputFormat: ImageFormat,
  forceDifferentIfSameExt = false
): string {
  const dot = originalName.lastIndexOf('.');
  const stem = dot > 0 ? originalName.slice(0, dot) : originalName;
  const origExt = dot > 0 ? originalName.slice(dot + 1).toLowerCase() : '';
  const targetExt = formatToExt(outputFormat);
  const sameExt =
    origExt === targetExt || (origExt === 'jpeg' && targetExt === 'jpg');
  const effectiveSuffix =
    forceDifferentIfSameExt && sameExt && !suffix ? '-zippix' : suffix;
  return `${stem}${effectiveSuffix}.${targetExt}`;
}

export function toEngineOptions(
  settings: CompressSettings,
  preserveExif: boolean
): EngineCompressOptions {
  const w = parseInt(settings.width.trim(), 10);
  const h = parseInt(settings.height.trim(), 10);
  const width = Number.isFinite(w) && w > 0 ? Math.min(w, 65535) : null;
  const height = Number.isFinite(h) && h > 0 ? Math.min(h, 65535) : null;

  const multiplier = settings.targetSizeUnit === 'MB' ? 1024 * 1024 : 1024;
  const maxBytes = Math.max(
    1024,
    Math.round((settings.targetSizeValue || 200) * multiplier)
  );

  return {
    resize: {
      width,
      height,
      keepAspectRatio: settings.keepAspectRatio,
      mode: settings.keepAspectRatio ? 'contain' : settings.resizeMode,
    },
    mode:
      settings.compressionKind === 'strength'
        ? { kind: 'strength', value: Math.min(10, Math.max(0, settings.strength)) }
        : { kind: 'targetSize', maxBytes },
    targetFormat: settings.targetFormat,
    preserveExif,
  };
}
