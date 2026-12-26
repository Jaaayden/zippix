declare const __APP_TARGET__: 'desktop' | 'web';
declare const __APP_VERSION__: string;

export const APP_VERSION = typeof __APP_VERSION__ !== 'undefined' ? __APP_VERSION__ : '2026.12.0';

export function isTauriRuntime(): boolean {
  if (typeof window === 'undefined') return false;
  if (typeof __APP_TARGET__ !== 'undefined' && __APP_TARGET__ === 'web') {
    return false;
  }
  return '__TAURI_INTERNALS__' in window;
}
