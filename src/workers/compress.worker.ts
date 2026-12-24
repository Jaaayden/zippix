import type { EngineCompressOptions, ImageFormat } from '../types';

export interface WorkerRequest {
  id: string;
  fileName: string;
  buffer: ArrayBuffer;
  options: EngineCompressOptions;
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

function isAvifFile(bytes: Uint8Array, fileName: string): boolean {
  const ext = fileName.split('.').pop()?.toLowerCase() ?? '';
  if (ext === 'avif') return true;
  if (bytes.length >= 12) {
    const ftyp =
      String.fromCharCode(bytes[4], bytes[5], bytes[6], bytes[7]) === 'ftyp';
    if (ftyp) {
      const brand = String.fromCharCode(bytes[8], bytes[9], bytes[10], bytes[11]);
      if (brand === 'avif' || brand === 'avis') {
        return true;
      }
    }
  }
  return false;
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
  if (bytes.length >= 12) {
    const ftyp =
      String.fromCharCode(bytes[4], bytes[5], bytes[6], bytes[7]) === 'ftyp';
    if (ftyp) {
      const brand = String.fromCharCode(bytes[8], bytes[9], bytes[10], bytes[11]);
      if (['heic', 'heix', 'hevc', 'hevx', 'heim', 'heis', 'mif1'].includes(brand)) {
        return true;
      }
    }
  }
  return false;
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

self.onmessage = async (event: MessageEvent<WorkerRequest>) => {
  const { id, fileName, buffer, options } = event.data;
  const started = performance.now();
  try {
    const wasm = await ensureWasm();
    const input = new Uint8Array(buffer);
    const heic = isHeicFile(input, fileName);
    const avif = !heic && isAvifFile(input, fileName);

    let result: WasmCompressResult;

    if (heic) {
      if (options.targetFormat === 'heic' || options.targetFormat === 'original') {
        throw new Error(
          'Web build does not support HEIC output; choose WebP / JPG / PNG / AVIF'
        );
      }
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
          note: null,
        };
      } else {
        result = wasm.compress_rgba_with_source_wasm(
          decoded.rgba,
          decoded.width,
          decoded.height,
          'heic',
          input,
          true,
          JSON.stringify(options)
        );
      }
    } else if (avif) {
      const decoded = await decodeWithBrowser(buffer, 'image/avif');
      if (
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
          note: null,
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
          options.targetFormat === 'original' &&
          noResize &&
          out.bytes.byteLength >= input.byteLength;
        result = skipped
          ? { ...out, bytes: input, skippedNoSavings: true }
          : out;
      }
    } else if (
      options.targetFormat === 'webp' ||
      (options.targetFormat === 'original' &&
        (fileName.toLowerCase().endsWith('.webp') ||
          (input.length >= 12 &&
            String.fromCharCode(input[8], input[9], input[10], input[11]) === 'WEBP')))
    ) {
      if (options.mode.kind === 'strength' && options.mode.value === 0) {
        result = wasm.compress_bytes_wasm(input, fileName, JSON.stringify(options));
      } else {
        const decoded = wasm.decode_and_resize_rgba(
          input,
          fileName,
          JSON.stringify(options.resize)
        );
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
        const noResize =
          decoded.originalWidth === decoded.outputWidth &&
          decoded.originalHeight === decoded.outputHeight;
        const skipped =
          options.targetFormat === 'original' &&
          noResize &&
          outBytes.byteLength >= input.byteLength;
        result = {
          bytes: skipped ? input : outBytes,
          inputFormat: decoded.inputFormat,
          outputFormat: 'webp',
          originalWidth: decoded.originalWidth,
          originalHeight: decoded.originalHeight,
          outputWidth: decoded.outputWidth,
          outputHeight: decoded.outputHeight,
          skippedNoSavings: skipped,
          note:
            decoded.inputFormat === 'gif' ? 'GIF first frame converted to WebP' : null,
        };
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
