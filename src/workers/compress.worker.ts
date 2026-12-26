import type {
  AnimationKind,
  EngineCompressOptions,
  ImageFormat,
  TargetFormat,
} from '../types';

export interface WorkerRequest {
  id: string;
  fileName: string;
  buffer: ArrayBuffer;
  options: EngineCompressOptions;
  targetFormatOverride?: TargetFormat;
  skipResize?: boolean;
}

export type WorkerResponse =
  | {
      id: string;
      ok: true;
      bytes: ArrayBuffer;
      inputFormat: ImageFormat;
      outputFormat: ImageFormat;
      originalWidth: number;
      originalHeight: number;
      outputWidth: number;
      outputHeight: number;
      skippedNoSavings: boolean;
      note: string | null;
      elapsedMs: number;
    }
  | {
      id: string;
      ok: false;
      error: string;
    };

interface WasmCompressResult {
  bytes: Uint8Array;
  inputFormat: ImageFormat;
  outputFormat: ImageFormat;
  originalWidth: number;
  originalHeight: number;
  outputWidth: number;
  outputHeight: number;
  skippedNoSavings: boolean;
  note: string | null;
}

interface WasmDecodedRgba {
  rgba: Uint8Array;
  inputFormat: ImageFormat;
  originalWidth: number;
  originalHeight: number;
  outputWidth: number;
  outputHeight: number;
}

interface WasmModule {
  default: (module_or_path?: unknown) => Promise<unknown>;
  compress_bytes_wasm: (
    input: Uint8Array,
    fileName: string,
    optionsJson: string
  ) => WasmCompressResult;
  decode_and_resize_rgba: (
    input: Uint8Array,
    fileName: string,
    resizeJson: string
  ) => WasmDecodedRgba;
  compress_rgba_wasm: (
    rgba: Uint8Array,
    width: number,
    height: number,
    inputFormat: string,
    optionsJson: string
  ) => WasmCompressResult;
  compress_rgba_with_source_wasm: (
    rgba: Uint8Array,
    width: number,
    height: number,
    inputFormat: string,
    originalInput: Uint8Array,
    preserveSourceIcc: boolean,
    optionsJson: string
  ) => WasmCompressResult;
  resize_rgba_wasm: (
    rgba: Uint8Array,
    width: number,
    height: number,
    resizeJson: string
  ) => { rgba: Uint8Array; width: number; height: number };
  detect_animation_wasm: (input: Uint8Array, fileName: string) => AnimationKind | null;
  inject_webp_metadata_wasm: (
    webpBytes: Uint8Array,
    originalInput: Uint8Array,
    width: number,
    height: number,
    optionsJson: string
  ) => Uint8Array;
}

let wasmPromise: Promise<WasmModule> | null = null;
let webpEncodePromise: Promise<
  (data: ImageData, options?: { quality?: number; lossless?: number }) => Promise<ArrayBuffer>
> | null = null;
let heifModulePromise: Promise<unknown> | null = null;

async function ensureWasm(): Promise<WasmModule> {
  if (!wasmPromise) {
    wasmPromise = (async () => {
      const mod = (await import('../wasm-pkg/zippix_wasm.js')) as unknown as WasmModule;
      await mod.default();
      return mod;
    })();
  }
  return wasmPromise;
}

async function ensureWebpEncoder() {
  if (!webpEncodePromise) {
    webpEncodePromise = (async () => {
      const mod = await import('@jsquash/webp/encode');
      return mod.default;
    })();
  }
  return webpEncodePromise;
}

async function decodeHeicWithLibheif(
  buffer: ArrayBuffer
): Promise<{ rgba: Uint8Array; width: number; height: number }> {
  if (!heifModulePromise) {
    heifModulePromise = (async () => {
      const mod = await import('libheif-js/libheif-wasm/libheif-bundle.mjs');
      return typeof mod.default === 'function' ? await mod.default() : mod;
    })();
  }
  const libheif = (await heifModulePromise) as {
    HeifDecoder: new () => {
      decode: (data: Uint8Array) => Array<{
        get_width: () => number;
        get_height: () => number;
        display: (
          img: { data: Uint8ClampedArray; width: number; height: number },
          cb: (res: unknown) => void
        ) => void;
      }>;
    };
  };
  const decoder = new libheif.HeifDecoder();
  const images = decoder.decode(new Uint8Array(buffer));
  if (!images || images.length === 0) {
    throw new Error('HEIC decode failed: no valid image frame found');
  }
  const image = images[0];
  const width = image.get_width();
  const height = image.get_height();
  const data = new Uint8ClampedArray(width * height * 4);
  await new Promise<void>((resolve, reject) => {
    image.display({ data, width, height }, (result) => {
      if (!result) {
        reject(new Error('HEIC pixel render failed'));
      } else {
        resolve();
      }
    });
  });
  return { rgba: new Uint8Array(data.buffer), width, height };
}

function strengthToWebpQuality(strength: number): number {
  const table = [100, 92, 86, 80, 74, 68, 62, 55, 48, 40, 30];
  return table[Math.min(10, Math.max(0, strength))];
}

function ftypHasAnyBrand(bytes: Uint8Array, targets: string[]): boolean {
  if (bytes.length < 12) return false;
  const ftyp = String.fromCharCode(bytes[4], bytes[5], bytes[6], bytes[7]);
  if (ftyp !== 'ftyp') return false;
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

function isAvifFile(bytes: Uint8Array, fileName: string): boolean {
  const ext = fileName.split('.').pop()?.toLowerCase() ?? '';
  if (ext === 'avif') return true;
  return ftypHasAnyBrand(bytes, ['avif', 'avis']);
}

async function decodeWithBrowser(
  buffer: ArrayBuffer,
  mime: string
): Promise<{ rgba: Uint8Array; width: number; height: number }> {
  const blob = new Blob([buffer], { type: mime });
  const bitmap = await createImageBitmap(blob);
  try {
    const width = bitmap.width;
    const height = bitmap.height;
    const canvas = new OffscreenCanvas(width, height);
    const ctx = canvas.getContext('2d');
    if (!ctx) {
      throw new Error('Failed to create offscreen canvas context');
    }
    ctx.drawImage(bitmap, 0, 0);
    const imageData = ctx.getImageData(0, 0, width, height);
    return {
      rgba: new Uint8Array(imageData.data.buffer),
      width,
      height,
    };
  } finally {
    bitmap.close();
  }
}

function isHeicFile(bytes: Uint8Array, fileName: string): boolean {
  const ext = fileName.split('.').pop()?.toLowerCase() ?? '';
  if (ext === 'heic' || ext === 'heif') return true;
  return ftypHasAnyBrand(bytes, [
    'heic',
    'heix',
    'hevc',
    'hevx',
    'heim',
    'heis',
    'hevm',
    'hevs',
    'mif1',
    'msf1',
  ]);
}

async function encodeLossyWebp(
  rgba: Uint8Array,
  width: number,
  height: number,
  options: EngineCompressOptions
): Promise<Uint8Array> {
  const encodeWebp = await ensureWebpEncoder();
  const clamped = new Uint8ClampedArray(rgba.length);
  clamped.set(rgba);
  const imageData = new ImageData(clamped, width, height);

  if (options.mode.kind === 'strength') {
    if (options.mode.value === 0) {
      const buf = await encodeWebp(imageData, { lossless: 1, quality: 100 });
      return new Uint8Array(buf);
    }
    const q = strengthToWebpQuality(options.mode.value);
    const buf = await encodeWebp(imageData, { quality: q });
    return new Uint8Array(buf);
  }

  // Binary search target size for WebP (max 6 rounds)
  const maxBytes = options.mode.maxBytes;
  let lo = 5;
  let hi = 98;
  let best: Uint8Array | null = null;
  let smallest: Uint8Array | null = null;
  for (let i = 0; i < 6 && lo <= hi; i++) {
    const mid = Math.floor((lo + hi) / 2);
    const buf = new Uint8Array(await encodeWebp(imageData, { quality: mid }));
    if (!smallest || buf.byteLength < smallest.byteLength) smallest = buf;
    if (buf.byteLength <= maxBytes) {
      best = buf;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  if (best) return best;
  throw new Error(
    `Cannot compress to target size (smallest ~${Math.round((smallest?.byteLength ?? 0) / 1024)} KB)`
  );
}

function maybeInjectWebpMeta(
  wasm: WasmModule,
  webpBytes: Uint8Array,
  originalInput: Uint8Array,
  width: number,
  height: number,
  options: EngineCompressOptions
): Uint8Array {
  if (!options.preserveExif && !options.preserveIcc) return webpBytes;
  try {
    return wasm.inject_webp_metadata_wasm(
      webpBytes,
      originalInput,
      width,
      height,
      JSON.stringify(options)
    );
  } catch {
    return webpBytes;
  }
}

function animLabel(kind: AnimationKind): string {
  switch (kind) {
    case 'gif':
      return 'GIF';
    case 'webp':
      return 'Animated WebP';
    case 'apng':
      return 'APNG';
    case 'avif':
      return 'Animated AVIF';
    case 'heifSequence':
      return 'Animated HEIF';
  }
}

function fmtLabel(fmt: ImageFormat): string {
  switch (fmt) {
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

function appendNote(existing: string | null | undefined, msg: string): string {
  return existing && existing.length > 0 ? `${existing}; ${msg}` : msg;
}

self.onmessage = async (event: MessageEvent<WorkerRequest>) => {
  const { id, fileName, buffer, targetFormatOverride, skipResize } = event.data;
  const options: EngineCompressOptions = {
    ...event.data.options,
    targetFormat: targetFormatOverride ?? event.data.options.targetFormat,
    resize: skipResize
      ? { width: null, height: null, keepAspectRatio: true, mode: 'contain' }
      : event.data.options.resize,
  };
  const resizeActive = Boolean(
    (options.resize.width && options.resize.width > 0) ||
      (options.resize.height && options.resize.height > 0)
  );
  const started = performance.now();
  try {
    const wasm = await ensureWasm();
    const input = new Uint8Array(buffer);
    const avif = isAvifFile(input, fileName);
    const heic = !avif && isHeicFile(input, fileName);
    const animKind = wasm.detect_animation_wasm(input, fileName);

    let result: WasmCompressResult;

    if (heic) {
      const keepingHeic =
        options.targetFormat === 'heic' || options.targetFormat === 'original';
      if (animKind === 'heifSequence' && keepingHeic && !resizeActive) {
        if (options.mode.kind === 'targetSize' && input.byteLength > options.mode.maxBytes) {
          throw new Error(
            `Cannot compress to target size (target ${options.mode.maxBytes} B, smallest ~${input.byteLength} B)`
          );
        }
        result = {
          bytes: input,
          inputFormat: 'heic',
          outputFormat: 'heic',
          originalWidth: 0,
          originalHeight: 0,
          outputWidth: 0,
          outputHeight: 0,
          skippedNoSavings: true,
          note: 'Animated HEIF kept unchanged (animation re-encoding unsupported)',
        };
      } else if (keepingHeic) {
        if (animKind === 'heifSequence' && resizeActive) {
          const decoded = await decodeHeicWithLibheif(buffer);
          const resized = wasm.resize_rgba_wasm(
            decoded.rgba,
            decoded.width,
            decoded.height,
            JSON.stringify(options.resize)
          );
          if (resized.width === decoded.width && resized.height === decoded.height) {
            if (options.mode.kind === 'targetSize' && input.byteLength > options.mode.maxBytes) {
              throw new Error(
                `Cannot compress to target size (target ${options.mode.maxBytes} B, smallest ~${input.byteLength} B)`
              );
            }
            result = {
              bytes: input,
              inputFormat: 'heic',
              outputFormat: 'heic',
              originalWidth: decoded.width,
              originalHeight: decoded.height,
              outputWidth: decoded.width,
              outputHeight: decoded.height,
              skippedNoSavings: true,
              note: 'Animated HEIF kept unchanged (animation re-encoding unsupported)',
            };
          } else {
            throw new Error(
              'Web build does not support HEIC output; choose WebP / JPG / PNG / AVIF'
            );
          }
        } else {
          throw new Error(
            'Web build does not support HEIC output; choose WebP / JPG / PNG / AVIF'
          );
        }
      } else {
        const decoded = await decodeHeicWithLibheif(buffer);
        if (options.targetFormat === 'webp') {
          const resized = wasm.resize_rgba_wasm(
            decoded.rgba,
            decoded.width,
            decoded.height,
            JSON.stringify(options.resize)
          );
          const rawWebp = await encodeLossyWebp(
            resized.rgba,
            resized.width,
            resized.height,
            options
          );
          const outBytes = maybeInjectWebpMeta(
            wasm,
            rawWebp,
            input,
            resized.width,
            resized.height,
            options
          );
          result = {
            bytes: outBytes,
            inputFormat: 'heic',
            outputFormat: 'webp',
            originalWidth: decoded.width,
            originalHeight: decoded.height,
            outputWidth: resized.width,
            outputHeight: resized.height,
            skippedNoSavings: false,
            note:
              animKind === 'heifSequence'
                ? 'Animated HEIF first frame converted to WebP'
                : null,
          };
        } else {
          const out = wasm.compress_rgba_with_source_wasm(
            decoded.rgba,
            decoded.width,
            decoded.height,
            'heic',
            input,
            true,
            JSON.stringify(options)
          );
          const note =
            animKind === 'heifSequence'
              ? appendNote(
                  out.note,
                  `Animated HEIF first frame converted to ${fmtLabel(out.outputFormat)}`
                )
              : out.note;
          result = { ...out, note };
        }
      }
    } else if (avif) {
      const keepingAvif =
        options.targetFormat === 'original' || options.targetFormat === 'avif';
      if (animKind === 'avif' && keepingAvif && !resizeActive) {
        if (options.mode.kind === 'targetSize' && input.byteLength > options.mode.maxBytes) {
          throw new Error(
            `Cannot compress to target size (target ${options.mode.maxBytes} B, smallest ~${input.byteLength} B)`
          );
        }
        const decoded = await decodeWithBrowser(buffer, 'image/avif').catch(() => ({
          width: 0,
          height: 0,
        }));
        result = {
          bytes: input,
          inputFormat: 'avif',
          outputFormat: 'avif',
          originalWidth: decoded.width,
          originalHeight: decoded.height,
          outputWidth: decoded.width,
          outputHeight: decoded.height,
          skippedNoSavings: true,
          note: 'Animated AVIF kept unchanged (animation re-encoding unsupported)',
        };
      } else {
        const decoded = await decodeWithBrowser(buffer, 'image/avif');
        const preResized =
          animKind === 'avif' && keepingAvif
            ? wasm.resize_rgba_wasm(
                decoded.rgba,
                decoded.width,
                decoded.height,
                JSON.stringify(options.resize)
              )
            : null;
        if (
          preResized &&
          preResized.width === decoded.width &&
          preResized.height === decoded.height
        ) {
          if (options.mode.kind === 'targetSize' && input.byteLength > options.mode.maxBytes) {
            throw new Error(
              `Cannot compress to target size (target ${options.mode.maxBytes} B, smallest ~${input.byteLength} B)`
            );
          }
          result = {
            bytes: input,
            inputFormat: 'avif',
            outputFormat: 'avif',
            originalWidth: decoded.width,
            originalHeight: decoded.height,
            outputWidth: decoded.width,
            outputHeight: decoded.height,
            skippedNoSavings: true,
            note: 'Animated AVIF kept unchanged (animation re-encoding unsupported)',
          };
        } else if (
          options.targetFormat === 'webp' &&
          !(options.mode.kind === 'strength' && options.mode.value === 0)
        ) {
          const resized = wasm.resize_rgba_wasm(
            decoded.rgba,
            decoded.width,
            decoded.height,
            JSON.stringify(options.resize)
          );
          const rawWebp = await encodeLossyWebp(
            resized.rgba,
            resized.width,
            resized.height,
            options
          );
          const outBytes = maybeInjectWebpMeta(
            wasm,
            rawWebp,
            input,
            resized.width,
            resized.height,
            { ...options, preserveIcc: false }
          );
          result = {
            bytes: outBytes,
            inputFormat: 'avif',
            outputFormat: 'webp',
            originalWidth: decoded.width,
            originalHeight: decoded.height,
            outputWidth: resized.width,
            outputHeight: resized.height,
            skippedNoSavings: false,
            note:
              animKind === 'avif'
                ? 'Animated AVIF first frame converted to WebP'
                : null,
          };
        } else {
          const out = wasm.compress_rgba_with_source_wasm(
            decoded.rgba,
            decoded.width,
            decoded.height,
            'avif',
            input,
            false,
            JSON.stringify(options)
          );
          const noResize =
            out.originalWidth === out.outputWidth &&
            out.originalHeight === out.outputHeight;
          const skipped =
            keepingAvif &&
            noResize &&
            out.bytes.byteLength >= input.byteLength;
          let note = out.note;
          if (animKind === 'avif') {
            if (!keepingAvif && out.outputFormat !== 'avif') {
              note = appendNote(
                note,
                `Animated AVIF first frame converted to ${fmtLabel(out.outputFormat)}`
              );
            } else if (!noResize) {
              note = appendNote(note, 'Animated AVIF resized to first frame only');
            }
          }
          result = skipped
            ? { ...out, bytes: input, skippedNoSavings: true, note }
            : { ...out, note };
        }
      }
    } else if (
      options.targetFormat === 'webp' ||
      (options.targetFormat === 'original' &&
        (fileName.toLowerCase().endsWith('.webp') ||
          (input.length >= 12 &&
            String.fromCharCode(input[8], input[9], input[10], input[11]) === 'WEBP')))
    ) {
      const keepingWebp =
        options.targetFormat === 'original' || options.targetFormat === 'webp';
      if (animKind === 'webp' && keepingWebp && !resizeActive) {
        result = wasm.compress_bytes_wasm(input, fileName, JSON.stringify(options));
      } else if (options.mode.kind === 'strength' && options.mode.value === 0) {
        result = wasm.compress_bytes_wasm(input, fileName, JSON.stringify(options));
      } else {
        const decoded = wasm.decode_and_resize_rgba(
          input,
          fileName,
          JSON.stringify(options.resize)
        );
        const noResize =
          decoded.originalWidth === decoded.outputWidth &&
          decoded.originalHeight === decoded.outputHeight;
        if (
          animKind === 'webp' &&
          decoded.inputFormat === 'webp' &&
          keepingWebp &&
          noResize
        ) {
          if (options.mode.kind === 'targetSize' && input.byteLength > options.mode.maxBytes) {
            throw new Error(
              `Cannot compress to target size (target ${options.mode.maxBytes} B, smallest ~${input.byteLength} B)`
            );
          }
          result = {
            bytes: input,
            inputFormat: 'webp',
            outputFormat: 'webp',
            originalWidth: decoded.originalWidth,
            originalHeight: decoded.originalHeight,
            outputWidth: decoded.originalWidth,
            outputHeight: decoded.originalHeight,
            skippedNoSavings: true,
            note: 'Animated WebP kept unchanged (animation re-encoding unsupported)',
          };
        } else {
          const rawWebp = await encodeLossyWebp(
            decoded.rgba,
            decoded.outputWidth,
            decoded.outputHeight,
            options
          );
          const outBytes = maybeInjectWebpMeta(
            wasm,
            rawWebp,
            input,
            decoded.outputWidth,
            decoded.outputHeight,
            options
          );
          const skipped =
            (options.targetFormat === 'original' ||
              options.targetFormat === decoded.inputFormat) &&
            noResize &&
            outBytes.byteLength >= input.byteLength;
          let note: string | null = null;
          if (animKind) {
            if (decoded.inputFormat !== 'webp') {
              note = `${animLabel(animKind)} first frame converted to WebP`;
            } else if (!noResize) {
              note = `${animLabel(animKind)} resized to first frame only`;
            }
          }
          result = {
            bytes: skipped ? input : outBytes,
            inputFormat: decoded.inputFormat,
            outputFormat: 'webp',
            originalWidth: decoded.originalWidth,
            originalHeight: decoded.originalHeight,
            outputWidth: decoded.outputWidth,
            outputHeight: decoded.outputHeight,
            skippedNoSavings: skipped,
            note,
          };
        }
      }
    } else {
      result = wasm.compress_bytes_wasm(input, fileName, JSON.stringify(options));
    }

    const outCopy = new Uint8Array(result.bytes.byteLength);
    outCopy.set(result.bytes);
    const outBuffer = outCopy.buffer;

    const msg: WorkerResponse = {
      id,
      ok: true,
      bytes: outBuffer,
      inputFormat: result.inputFormat,
      outputFormat: result.outputFormat,
      originalWidth: result.originalWidth,
      originalHeight: result.originalHeight,
      outputWidth: result.outputWidth,
      outputHeight: result.outputHeight,
      skippedNoSavings: result.skippedNoSavings,
      note: result.note,
      elapsedMs: Math.round(performance.now() - started),
    };
    (self as unknown as Worker).postMessage(msg, [outBuffer]);
  } catch (err) {
    const msg: WorkerResponse = {
      id,
      ok: false,
      error: err instanceof Error ? err.message : String(err),
    };
    (self as unknown as Worker).postMessage(msg);
  }
};
