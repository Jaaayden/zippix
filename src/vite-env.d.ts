/// <reference types="vite/client" />

declare module 'libheif-js/libheif-wasm/libheif-bundle.mjs' {
  const initLibheif: (options?: Record<string, unknown>) => Promise<{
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
  }>;
  export default initLibheif;
}
