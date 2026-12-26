import { useEffect } from 'react';
import { AlertTriangle, Film, ShieldCheck, SkipForward, X } from 'lucide-react';
import { useI18n } from '../i18n';
import type { ImageTask } from '../types';

export type AnimatedPromptChoice = 'keepFormat' | 'skip' | 'convert' | 'cancel';

interface AnimatedGuardModalProps {
  open: boolean;
  animatedTasks: ImageTask[];
  isOverwrite: boolean;
  onChoose: (choice: AnimatedPromptChoice) => void;
}

const MAX_PREVIEW_NAMES = 5;

export function AnimatedGuardModal({
  open,
  animatedTasks,
  isOverwrite,
  onChoose,
}: AnimatedGuardModalProps) {
  const { dict } = useI18n();

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        onChoose('cancel');
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, onChoose]);

  if (!open || animatedTasks.length === 0) return null;

  const previewNames = animatedTasks.slice(0, MAX_PREVIEW_NAMES);
  const remaining = animatedTasks.length - previewNames.length;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-[2px]"
      onClick={() => onChoose('cancel')}
    >
      <div
        className="flex w-full max-w-md flex-col overflow-hidden rounded-2xl border"
        style={{
          background: 'var(--bg-surface)',
          borderColor: 'var(--border-color)',
          boxShadow: 'var(--shadow-modal)',
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="flex items-center justify-between border-b px-5 py-3.5"
          style={{ borderColor: 'var(--border-color)' }}
        >
          <div className="flex items-center gap-2">
            <Film className="h-4 w-4 shrink-0" style={{ color: 'var(--warning)' }} />
            <h2 className="text-sm font-semibold" style={{ color: 'var(--text-primary)' }}>
              {dict.animatedModal.title(animatedTasks.length)}
            </h2>
          </div>
          <button
            type="button"
            onClick={() => onChoose('cancel')}
            className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg hover:bg-[var(--bg-hover)]"
            style={{ color: 'var(--text-secondary)' }}
            aria-label={dict.app.close}
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-3 px-5 py-4 text-xs">
          <p className="leading-relaxed" style={{ color: 'var(--text-secondary)' }}>
            {dict.animatedModal.description}
          </p>

          <ul
            className="max-h-32 space-y-1 overflow-y-auto rounded-lg border px-3 py-2 font-mono text-[11px]"
            style={{
              background: 'var(--bg-subtle)',
              borderColor: 'var(--border-color)',
              color: 'var(--text-primary)',
            }}
          >
            {previewNames.map((t) => (
              <li key={t.id} className="truncate" title={t.relativePath || t.name}>
                {t.name}
              </li>
            ))}
            {remaining > 0 && (
              <li style={{ color: 'var(--text-muted)' }}>
                {dict.animatedModal.moreFiles(remaining)}
              </li>
            )}
          </ul>

          {isOverwrite && (
            <div
              className="flex items-start gap-2 rounded-lg px-3 py-2 text-[11px] leading-relaxed"
              style={{
                background: 'var(--warning-soft)',
                color: 'var(--warning)',
              }}
            >
              <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
              <span>{dict.animatedModal.overwriteWarning}</span>
            </div>
          )}

          <div className="space-y-2 pt-1">
            <button
              type="button"
              onClick={() => onChoose('keepFormat')}
              className="flex w-full cursor-pointer items-start gap-2.5 rounded-xl border px-3.5 py-2.5 text-left transition-colors hover:opacity-95"
              style={{
                background: 'var(--accent-soft)',
                borderColor: 'var(--accent)',
              }}
            >
              <ShieldCheck
                className="mt-0.5 h-4 w-4 shrink-0"
                style={{ color: 'var(--accent)' }}
              />
              <div className="min-w-0">
                <div className="text-xs font-semibold" style={{ color: 'var(--accent)' }}>
                  {dict.animatedModal.keepFormat}
                </div>
                <div className="mt-0.5 text-[11px]" style={{ color: 'var(--text-secondary)' }}>
                  {dict.animatedModal.keepFormatDesc}
                </div>
              </div>
            </button>

            <button
              type="button"
              onClick={() => onChoose('skip')}
              className="flex w-full cursor-pointer items-start gap-2.5 rounded-xl border px-3.5 py-2.5 text-left transition-colors hover:bg-[var(--bg-hover)]"
              style={{
                borderColor: 'var(--border-color)',
              }}
            >
              <SkipForward
                className="mt-0.5 h-4 w-4 shrink-0"
                style={{ color: 'var(--text-secondary)' }}
              />
              <div className="min-w-0">
                <div className="text-xs font-medium" style={{ color: 'var(--text-primary)' }}>
                  {dict.animatedModal.skipAnimated}
                </div>
                <div className="mt-0.5 text-[11px]" style={{ color: 'var(--text-secondary)' }}>
                  {dict.animatedModal.skipAnimatedDesc}
                </div>
              </div>
            </button>

            <button
              type="button"
              onClick={() => onChoose('convert')}
              className="flex w-full cursor-pointer items-start gap-2.5 rounded-xl border px-3.5 py-2.5 text-left transition-colors hover:bg-[var(--bg-hover)]"
              style={{
                borderColor: 'var(--border-color)',
              }}
            >
              <AlertTriangle
                className="mt-0.5 h-4 w-4 shrink-0"
                style={{ color: 'var(--warning)' }}
              />
              <div className="min-w-0">
                <div className="text-xs font-medium" style={{ color: 'var(--text-primary)' }}>
                  {dict.animatedModal.convertFirstFrame}
                </div>
                <div className="mt-0.5 text-[11px]" style={{ color: 'var(--text-secondary)' }}>
                  {dict.animatedModal.convertFirstFrameDesc}
                </div>
              </div>
            </button>
          </div>
        </div>

        <div
          className="flex justify-end border-t px-5 py-2.5"
          style={{ borderColor: 'var(--border-color)' }}
        >
          <button
            type="button"
            onClick={() => onChoose('cancel')}
            className="cursor-pointer rounded-full border px-3.5 py-1 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)]"
            style={{
              borderColor: 'var(--border-color)',
              color: 'var(--text-secondary)',
            }}
          >
            {dict.animatedModal.cancel}
          </button>
        </div>
      </div>
    </div>
  );
}
