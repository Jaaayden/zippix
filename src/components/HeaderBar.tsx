import { ExternalLink, Loader2, Settings, Sparkles } from 'lucide-react';
import { useI18n } from '../i18n';
import type { UpdateState } from '../types';

const RELEASES_URL = 'https://github.com/Jaaayden/zippix/releases';

const isMac =
  typeof navigator !== 'undefined' && /mac/i.test(navigator.platform || navigator.userAgent);

interface HeaderBarProps {
  isDesktop: boolean;
  appVersion: string;
  updateState: UpdateState;
  onOpenUpdateModal: () => void;
  onOpenSettings: () => void;
}

export function HeaderBar({
  isDesktop,
  appVersion,
  updateState,
  onOpenUpdateModal,
  onOpenSettings,
}: HeaderBarProps) {
  const { dict } = useI18n();

  return (
    <header
      className="flex h-13 shrink-0 items-center justify-between border-b px-4"
      style={{
        background: 'var(--bg-surface)',
        borderColor: 'var(--border-color)',
      }}
    >
      <div className="flex items-center gap-2.5">
        <img
          src="./icon-192.png"
          alt="Zippix"
          className="h-8 w-8"
          draggable={false}
        />
        <div className="flex items-baseline gap-1.5">
          <span className="text-[15px] font-semibold tracking-tight">Zippix</span>
          {dict.app.taglineBadge && (
            <span
              className="rounded px-1.5 py-0.5 text-[10px] font-medium"
              style={{
                background: 'var(--bg-subtle)',
                color: 'var(--text-secondary)',
              }}
            >
              {dict.app.taglineBadge}
            </span>
          )}
          <span
            className="rounded px-1.5 py-0.5 font-mono text-[10px]"
            style={{
              background: 'var(--bg-subtle)',
              color: 'var(--text-muted)',
            }}
          >
            v{appVersion}
          </span>
        </div>
      </div>

      <div className="flex items-center gap-2">
        {isDesktop &&
          updateState.info &&
          (updateState.status === 'available' ||
            updateState.status === 'downloading' ||
            updateState.status === 'ready') && (
            <button
              type="button"
              onClick={onOpenUpdateModal}
              className="flex cursor-pointer items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs font-medium text-white transition-opacity hover:opacity-90"
              style={{
                background:
                  updateState.status === 'ready'
                    ? 'var(--success)'
                    : 'var(--accent)',
              }}
            >
              {updateState.status === 'downloading' ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Sparkles className="h-3.5 w-3.5" />
              )}
              {updateState.status === 'ready'
                ? dict.header.updateReady(updateState.info.version)
                : updateState.status === 'downloading'
                  ? dict.header.updateDownloading(updateState.progress?.percent ?? null)
                  : dict.header.updateAvailable(updateState.info.version)}
            </button>
          )}
        {!isDesktop && (
          <a
            href={RELEASES_URL}
            target="_blank"
            rel="noreferrer"
            className="flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)]"
            style={{
              borderColor: 'var(--border-color)',
              color: 'var(--text-primary)',
            }}
          >
            <ExternalLink className="h-3.5 w-3.5" />
            {dict.app.downloadDesktop}
          </a>
        )}
        <button
          type="button"
          onClick={onOpenSettings}
          title={`${dict.app.settings} (${isMac ? '⌘,' : 'Ctrl+,'})`}
          className="flex cursor-pointer items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)]"
          style={{
            borderColor: 'var(--border-color)',
            color: 'var(--text-primary)',
          }}
        >
          <Settings className="h-3.5 w-3.5" />
          {dict.app.settings}
        </button>
      </div>
    </header>
  );
}
