import { useEffect } from 'react';
import {
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  Download,
  ExternalLink,
  Loader2,
  RefreshCw,
  Sparkles,
  X,
} from 'lucide-react';
import { useI18n } from '../i18n';
import type { Language, UpdateState } from '../types';
import { formatBytes } from '../utils/format';

interface UpdateModalProps {
  open: boolean;
  onClose: () => void;
  appVersion: string;
  updateState: UpdateState;
  isRunning: boolean;
  onInstallNow: () => void;
  onSkipVersion: (version: string) => void;
  onOpenReleases: () => void;
}

function formatReleaseDate(raw: string | undefined, lang: Language): string | null {
  if (!raw) return null;
  const d = new Date(raw);
  if (Number.isNaN(d.getTime())) return null;
  return d.toLocaleDateString(lang === 'zh-CN' ? 'zh-CN' : 'en-US', {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
  });
}

export function UpdateModal({
  open,
  onClose,
  appVersion,
  updateState,
  isRunning,
  onInstallNow,
  onSkipVersion,
  onOpenReleases,
}: UpdateModalProps) {
  const { lang, dict } = useI18n();
  const isBusy =
    updateState.status === 'downloading' || updateState.status === 'installing';

  useEffect(() => {
    if (!open || isBusy) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, isBusy, onClose]);

  if (!open) return null;

  const { status, info, progress, error } = updateState;
  const currentVersion = info?.currentVersion || appVersion;
  const nextVersion = info?.version ?? '';
  const releaseDate = formatReleaseDate(info?.date, lang);
  const isReady = status === 'ready';
  const isError = status === 'error';
  const showProgress =
    status === 'downloading' || status === 'installing' || status === 'ready';
  const percent =
    isReady || status === 'installing' ? 100 : (progress?.percent ?? null);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/45 p-4 backdrop-blur-[2px]"
      onClick={isBusy ? undefined : onClose}
    >
      <div
        className="w-full max-w-md rounded-2xl border p-5"
        style={{
          background: 'var(--bg-surface)',
          borderColor: 'var(--border-color)',
          boxShadow: 'var(--shadow-modal)',
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="mb-4 flex items-start justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div
              className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl"
              style={{
                background: isError
                  ? 'var(--danger-soft)'
                  : isReady
                    ? 'var(--success-soft)'
                    : 'var(--accent-soft)',
                color: isError
                  ? 'var(--danger)'
                  : isReady
                    ? 'var(--success)'
                    : 'var(--accent)',
              }}
            >
              {isError ? (
                <AlertTriangle className="h-4 w-4" />
              ) : isReady ? (
                <CheckCircle2 className="h-4 w-4" />
              ) : (
                <Sparkles className="h-4 w-4" />
              )}
            </div>
            <div>
              <h2 className="text-base font-semibold" style={{ color: 'var(--text-primary)' }}>
                {isReady
                  ? dict.updateModal.readyTitle
                  : isError
                    ? dict.updateModal.errorTitle
                    : status === 'installing'
                      ? dict.updateModal.installingTitle
                      : dict.updateModal.availableTitle}
              </h2>
              {nextVersion && (
                <div className="mt-0.5 flex items-center gap-1.5 font-mono text-[11px]">
                  <span style={{ color: 'var(--text-muted)' }}>v{currentVersion}</span>
                  <ArrowRight className="h-3 w-3" style={{ color: 'var(--text-muted)' }} />
                  <span
                    className="rounded px-1.5 py-0.5 font-semibold"
                    style={{ background: 'var(--accent-soft)', color: 'var(--accent)' }}
                  >
                    v{nextVersion}
                  </span>
                  {releaseDate && (
                    <span style={{ color: 'var(--text-muted)' }}>· {releaseDate}</span>
                  )}
                </div>
              )}
            </div>
          </div>

          <button
            type="button"
            onClick={onClose}
            disabled={isBusy}
            className="flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg transition-colors hover:bg-[var(--bg-hover)] disabled:cursor-not-allowed disabled:opacity-45"
            style={{ color: 'var(--text-secondary)' }}
            aria-label={dict.app.close}
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Release notes */}
        {info && (
          <div className="mb-4">
            <div className="mb-1.5 text-xs font-medium" style={{ color: 'var(--text-secondary)' }}>
              {dict.updateModal.releaseNotes}
            </div>
            <div
              className="max-h-44 overflow-y-auto rounded-xl border p-3 text-xs leading-relaxed whitespace-pre-wrap"
              style={{
                background: 'var(--bg-subtle)',
                borderColor: 'var(--border-color)',
                color: 'var(--text-primary)',
              }}
            >
              {info.body?.trim() || dict.updateModal.defaultNotes}
            </div>
          </div>
        )}

        {/* Download progress */}
        {showProgress && (
          <div className="mb-4 space-y-1.5">
            <div className="flex items-center justify-between text-xs">
              <span style={{ color: 'var(--text-secondary)' }}>
                {status === 'installing'
                  ? dict.updateModal.statusInstalling
                  : isReady
                    ? dict.updateModal.statusReady
                    : dict.updateModal.statusDownloading}
              </span>
              <span className="font-mono text-[11px]" style={{ color: 'var(--text-primary)' }}>
                {percent !== null ? `${percent}%` : dict.updateModal.downloadingShort}
              </span>
            </div>
            <div
              className="h-2 w-full overflow-hidden rounded-full"
              style={{ background: 'var(--bg-hover)' }}
            >
              <div
                className={`h-full rounded-full transition-all duration-150 ${
                  percent === null ? 'w-1/3 animate-pulse' : ''
                }`}
                style={{
                  width: percent !== null ? `${percent}%` : undefined,
                  background: isReady ? 'var(--success)' : 'var(--accent)',
                }}
              />
            </div>
            {progress && (
              <div className="text-[11px]" style={{ color: 'var(--text-muted)' }}>
                {progress.total
                  ? `${formatBytes(progress.downloaded)} / ${formatBytes(progress.total)}`
                  : dict.updateModal.downloadedProgress(formatBytes(progress.downloaded))}
              </div>
            )}
          </div>
        )}

        {/* Running batch warning */}
        {isRunning && !isError && (
          <div
            className="mb-4 flex items-center gap-2 rounded-xl px-3 py-2 text-xs"
            style={{
              background: 'var(--warning-soft)',
              color: 'var(--warning)',
            }}
          >
            <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
            <span>{dict.updateModal.runningWarning}</span>
          </div>
        )}

        {/* Error state */}
        {isError && error && (
          <div className="mb-4 space-y-2.5">
            <div
              className="rounded-xl border px-3 py-2.5 text-xs leading-relaxed"
              style={{
                background: 'var(--danger-soft)',
                borderColor: 'var(--danger)',
                color: 'var(--danger)',
              }}
            >
              {error}
            </div>
            <button
              type="button"
              onClick={onOpenReleases}
              className="flex cursor-pointer items-center gap-1.5 text-xs font-medium hover:underline"
              style={{ color: 'var(--accent)' }}
            >
              <ExternalLink className="h-3.5 w-3.5" />
              {dict.updateModal.manualDownload}
            </button>
          </div>
        )}

        {/* Footer actions */}
        <div className="flex items-center justify-between gap-2 pt-1">
          <div>
            {info && !isBusy && !isReady && (
              <button
                type="button"
                onClick={() => onSkipVersion(info.version)}
                className="cursor-pointer rounded-lg px-2 py-1.5 text-xs transition-colors hover:bg-[var(--bg-hover)]"
                style={{ color: 'var(--text-muted)' }}
              >
                {dict.updateModal.skipVersion}
              </button>
            )}
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onClose}
              disabled={isBusy}
              className="cursor-pointer rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)] disabled:cursor-not-allowed disabled:opacity-45"
              style={{
                borderColor: 'var(--border-color)',
                color: 'var(--text-secondary)',
              }}
            >
              {isError ? dict.updateModal.close : dict.updateModal.later}
            </button>

            {info && (
              <button
                type="button"
                onClick={onInstallNow}
                disabled={isBusy}
                className="flex cursor-pointer items-center gap-1.5 rounded-lg px-3.5 py-1.5 text-xs font-medium text-white transition-colors disabled:cursor-not-allowed disabled:opacity-70"
                style={{ background: isReady ? 'var(--success)' : 'var(--accent)' }}
              >
                {status === 'installing' || status === 'downloading' ? (
                  <>
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    {status === 'installing'
                      ? dict.updateModal.restarting
                      : dict.updateModal.downloading}
                  </>
                ) : isReady ? (
                  <>
                    <RefreshCw className="h-3.5 w-3.5" />
                    {dict.updateModal.restartNow}
                  </>
                ) : (
                  <>
                    <Download className="h-3.5 w-3.5" />
                    {isError ? dict.updateModal.retry : dict.updateModal.updateNow}
                  </>
                )}
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
