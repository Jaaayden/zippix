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
import type { UpdateState } from '../types';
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

function formatReleaseDate(raw?: string): string | null {
  if (!raw) return null;
  const d = new Date(raw);
  if (Number.isNaN(d.getTime())) return null;
  return d.toLocaleDateString('zh-CN', {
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
  if (!open) return null;

  const { status, info, progress, error } = updateState;
  const currentVersion = info?.currentVersion || appVersion;
  const nextVersion = info?.version ?? '';
  const releaseDate = formatReleaseDate(info?.date);
  const isBusy = status === 'downloading' || status === 'installing';
  const isReady = status === 'ready';
  const isError = status === 'error';
  const showProgress =
    status === 'downloading' || status === 'installing' || status === 'ready';
  const percent = isReady || status === 'installing' ? 100 : (progress?.percent ?? null);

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
                  ? '更新已就绪'
                  : isError
                    ? '更新失败'
                    : status === 'installing'
                      ? '正在安装更新…'
                      : '发现新版本'}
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
            aria-label="关闭"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Release notes */}
        {info && (
          <div className="mb-4">
            <div className="mb-1.5 text-xs font-medium" style={{ color: 'var(--text-secondary)' }}>
              更新说明
            </div>
            <div
              className="max-h-44 overflow-y-auto rounded-xl border p-3 text-xs leading-relaxed whitespace-pre-wrap"
              style={{
                background: 'var(--bg-subtle)',
                borderColor: 'var(--border-color)',
                color: 'var(--text-primary)',
              }}
            >
              {info.body?.trim() || '包含性能优化与问题修复，建议更新至最新版本。'}
            </div>
          </div>
        )}

        {/* Download progress */}
        {showProgress && (
          <div className="mb-4 space-y-1.5">
            <div className="flex items-center justify-between text-xs">
              <span style={{ color: 'var(--text-secondary)' }}>
                {status === 'installing'
                  ? '正在安装并准备重启应用…'
                  : isReady
                    ? '安装包已下载完成，点击重启即可完成更新'
                    : '正在下载更新包…'}
              </span>
              <span className="font-mono text-[11px]" style={{ color: 'var(--text-primary)' }}>
                {percent !== null ? `${percent}%` : '下载中'}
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
                  : `已下载 ${formatBytes(progress.downloaded)}`}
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
            <span>当前有压缩任务正在进行，立即重启将中断未完成任务。</span>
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
              前往 GitHub Releases 手动下载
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
                跳过此版本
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
              {isError ? '关闭' : '稍后再说'}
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
                    {status === 'installing' ? '正在重启…' : '下载中…'}
                  </>
                ) : isReady ? (
                  <>
                    <RefreshCw className="h-3.5 w-3.5" />
                    立即重启更新
                  </>
                ) : (
                  <>
                    <Download className="h-3.5 w-3.5" />
                    {isError ? '重试更新' : '立即更新并重启'}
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
