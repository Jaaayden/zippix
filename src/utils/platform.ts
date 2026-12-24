export const isMacPlatform =
  typeof navigator !== 'undefined' &&
  /(macintosh|mac os|macintel|macppc|mac68k|^mac)/i.test(
    navigator.platform || navigator.userAgent
  );
