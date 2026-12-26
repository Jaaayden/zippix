export const isMacPlatform =
  typeof navigator !== 'undefined' &&
  /(macintosh|mac os|macintel|macppc|mac68k|^mac)/i.test(
    navigator.platform || navigator.userAgent
  );

export const isWindowsPlatform =
  typeof navigator !== 'undefined' &&
  /(win32|win64|windows|wince)/i.test(navigator.platform || navigator.userAgent);

export function normalizePathKey(path: string): string {
  if (isWindowsPlatform) {
    const normalized = path.replace(/\//g, '\\');
    const stripped = normalized.startsWith('\\\\?\\') ? normalized.slice(4) : normalized;
    return stripped.toLowerCase();
  }
  if (isMacPlatform) {
    return path.toLowerCase();
  }
  return path;
}
