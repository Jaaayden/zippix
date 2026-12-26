import { useEffect } from 'react';
import { AlertTriangle, X } from 'lucide-react';
import { useI18n } from '../i18n';

interface ConfirmRiskModalProps {
  mode: 'close' | 'clearAll' | 'clearCompleted' | null;
  count: number;
  onReviewAttention: () => void;
  onConfirmAnyway: () => void;
  onCancel: () => void;
}

export function ConfirmRiskModal({
  mode,
  count,
  onReviewAttention,
  onConfirmAnyway,
  onCancel,
}: ConfirmRiskModalProps) {
  const { dict } = useI18n();

  useEffect(() => {
    if (!mode) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        onCancel();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [mode, onCancel]);

  if (!mode) return null;

  const title =
    mode === 'close'
      ? dict.riskConfirmModal.titleClose
      : mode === 'clearCompleted'
        ? dict.riskConfirmModal.titleClearCompleted
        : dict.riskConfirmModal.titleClear;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-[2px]"
      onClick={onCancel}
    >
      <div
        className="flex w-full max-w-sm flex-col overflow-hidden rounded-2xl border"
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
            <AlertTriangle className="h-4 w-4 shrink-0" style={{ color: 'var(--warning)' }} />
            <h2 className="text-sm font-semibold" style={{ color: 'var(--text-primary)' }}>
              {title}
            </h2>
          </div>
          <button
            type="button"
            onClick={onCancel}
            className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg hover:bg-[var(--bg-hover)]"
            style={{ color: 'var(--text-secondary)' }}
            aria-label={dict.app.close}
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="px-5 py-4 text-xs leading-relaxed" style={{ color: 'var(--text-secondary)' }}>
          {dict.riskConfirmModal.description(count)}
        </div>

        <div
          className="flex items-center justify-end gap-2 border-t px-5 py-3"
          style={{ borderColor: 'var(--border-color)' }}
        >
          <button
            type="button"
            onClick={onReviewAttention}
            className="cursor-pointer rounded-full px-3.5 py-1.5 text-xs font-medium text-white transition-opacity hover:opacity-90"
            style={{ background: 'var(--accent)' }}
          >
            {dict.riskConfirmModal.reviewAttention}
          </button>
          <button
            type="button"
            onClick={onConfirmAnyway}
            className="cursor-pointer rounded-full border px-3.5 py-1.5 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)]"
            style={{
              borderColor: 'var(--danger)',
              color: 'var(--danger)',
            }}
          >
            {mode === 'close'
              ? dict.riskConfirmModal.closeAnyway
              : dict.riskConfirmModal.clearAnyway}
          </button>
        </div>
      </div>
    </div>
  );
}
