import React, { createContext, useContext, useMemo } from 'react';
import type { Language } from '../types';
import { en, type TranslationDict } from './en';
import { zhCN } from './zh-CN';

export type { TranslationDict };

const DICTS: Record<Language, TranslationDict> = {
  en,
  'zh-CN': zhCN,
};

export function normalizeLanguage(raw: string | undefined): Language {
  if (raw === 'zh-CN' || raw === 'zh') return 'zh-CN';
  return 'en';
}

export function getDict(lang: Language): TranslationDict {
  return DICTS[lang] ?? en;
}

function localizeSingleNote(part: string, dict: TranslationDict): string {
  const svgMatch = part.match(/^SVG rasterized to (.+)$/);
  if (svgMatch) return dict.notes.svgRasterized(svgMatch[1]);
  const gifMatch = part.match(/^GIF first frame converted to (.+)$/);
  if (gifMatch) return dict.notes.gifFirstFrame(gifMatch[1]);
  const keptMatch = part.match(/^(.+) kept unchanged \(animation re-encoding unsupported\)$/);
  if (keptMatch) return dict.notes.animatedKeptUnchanged(keptMatch[1]);
  const animFirstMatch = part.match(/^(.+) first frame converted to (.+)$/);
  if (animFirstMatch) return dict.notes.animatedFirstFrame(animFirstMatch[1], animFirstMatch[2]);
  const animResizeMatch = part.match(/^(.+) resized to first frame only$/);
  if (animResizeMatch) return dict.notes.animatedResizedFirstFrame(animResizeMatch[1]);
  if (part === 'Transparency flattened onto white for JPG') {
    return dict.notes.transparencyFlattened;
  }
  const uniqueMatch = part.match(/^Saved as (.+) to avoid overwriting existing file$/);
  if (uniqueMatch) return dict.notes.savedAsUnique(uniqueMatch[1]);
  if (part === 'Animated image skipped (kept untouched)') {
    return dict.notes.animatedSkipped;
  }
  return part;
}

export function localizeNote(
  note: string | undefined,
  dict: TranslationDict
): string | undefined {
  if (!note) return undefined;
  return note
    .split('; ')
    .map((part) => localizeSingleNote(part, dict))
    .join('; ');
}

export function formatUpdateError(err: unknown, dict: TranslationDict): string {
  const raw = err instanceof Error ? err.message : String(err);
  const lower = raw.toLowerCase();
  if (
    lower.includes('404') ||
    lower.includes('not found') ||
    lower.includes('latest.json')
  ) {
    return dict.errors.updateManifestMissing;
  }
  if (
    lower.includes('network') ||
    lower.includes('dns') ||
    lower.includes('timeout') ||
    lower.includes('error sending request') ||
    lower.includes('connect') ||
    lower.includes('fetch')
  ) {
    return dict.errors.updateNetwork;
  }
  return raw.length > 160 ? `${raw.slice(0, 160)}…` : raw;
}

interface I18nContextValue {
  lang: Language;
  dict: TranslationDict;
}

const I18nContext = createContext<I18nContextValue>({
  lang: 'en',
  dict: en,
});

export function I18nProvider({
  lang,
  children,
}: {
  lang: Language;
  children: React.ReactNode;
}) {
  const value = useMemo<I18nContextValue>(
    () => ({ lang, dict: getDict(lang) }),
    [lang]
  );
  return React.createElement(I18nContext.Provider, { value }, children);
}

export function useI18n(): I18nContextValue {
  return useContext(I18nContext);
}
