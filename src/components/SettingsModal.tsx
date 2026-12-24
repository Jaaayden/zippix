import { useEffect } from 'react';
import {
  CheckCircle2,
  ExternalLink,
  Languages,
  Loader2,
  Monitor,
  Moon,
  RefreshCw,
  Sun,
  X,
} from 'lucide-react';
import { useI18n } from '../i18n';
import type {
  AppSettings,
  Language,
  PlatformCapabilities,
  ThemeMode,
  UpdateState,
} from '../types';

const REPO_URL = 'https://github.com/Jaaayden/zippix';
const RELEASES_URL = 'https://github.com/Jaaayden/zippix/releases';

interface SettingsModalProps {
  open: boolean;
  onClose: () => void;
  settings: AppSettings;
  onChange: (next: AppSettings) => void;
  capabilities: PlatformCapabilities;
  appVersion: string;
  isDesktop: boolean;
  updateState: UpdateState;
  onCheckUpdate: () => void;
  onOpenUpdateModal: () => void;
  onOpenExternalUrl: (url: string) => void;
}

const LANGUAGE_OPTIONS: Array<{ value: Language; label: string }> = [
  { value: 'en', label: 'English' },
  { value: 'zh-CN', label: '简体中文' },
];

export function SettingsModal({
  open,
  onClose,
  settings,
  onChange,
  capabilities,
  appVersion,
  isDesktop,
  updateState,
  onCheckUpdate,
  onOpenUpdateModal,
  onOpenExternalUrl,
}: SettingsModalProps) {
  const { dict } = useI18n();

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  const isChecking = updateState.status === 'checking';
  const hasActionableUpdate =
    updateState.status === 'available' ||
    updateState.status === 'downloading' ||
    updateState.status === 'ready';

  const themeOptions: Array<{ value: ThemeMode; label: string; icon: typeof Sun }> = [
    { value: 'light', label: dict.settings.themeLight, icon: Sun },
    { value: 'dark', label: dict.settings.themeDark, icon: Moon },
    { value: 'system', label: dict.settings.themeSystem, icon: Monitor },
  ];

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/45 p-4 backdrop-blur-[2px]"
      onClick={onClose}
    >
      <div
        className="max-h-[85vh] w-full max-w-md overflow-y-auto rounded-2xl border p-5"
        style={{
          background: 'var(--bg-surface)',
          borderColor: 'var(--border-color)',
          boxShadow: 'var(--shadow-modal)',
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="mb-4 flex items-center justify-between">
          <h2 className="text-base font-semibold" style={{ color: 'var(--text-primary)' }}>
            {dict.settings.title}
          </h2>
          <button
            type="button"
            onClick={onClose}
            className="flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg transition-colors hover:bg-[var(--bg-hover)]"
            style={{ color: 'var(--text-secondary)' }}
            aria-label={dict.app.close}
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-4 text-sm">
          {/* Language */}
          <div>
            <div className="mb-1 flex items-center gap-1.5 font-medium" style={{ color: 'var(--text-primary)' }}>
              <Languages className="h-3.5 w-3.5" style={{ color: 'var(--text-secondary)' }} />
              {dict.settings.language}
            </div>
            <p className="mb-2 text-xs" style={{ color: 'var(--text-secondary)' }}>
              {dict.settings.languageDesc}
            </p>
            <div className="grid grid-cols-2 gap-2">
              {LANGUAGE_OPTIONS.map(({ value, label }) => {
                const active = settings.lang === value;
                return (
                  <button
                    key={value}
                    type="button"
                    onClick={() => onChange({ ...settings, lang: value })}
                    className="flex cursor-pointer items-center justify-center rounded-xl border px-3 py-2 text-xs font-medium transition-colors"
                    style={{
                      background: active ? 'var(--accent-soft)' : 'var(--bg-input)',
                      borderColor: active ? 'var(--accent)' : 'var(--border-color)',
                      color: active ? 'var(--accent)' : 'var(--text-primary)',
                    }}
                  >
                    {label}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Theme */}
          <div>
            <div className="mb-1 font-medium" style={{ color: 'var(--text-primary)' }}>
              {dict.settings.theme}
            </div>
            <p className="mb-2 text-xs" style={{ color: 'var(--text-secondary)' }}>
              {dict.settings.themeDesc}
            </p>
            <div className="grid grid-cols-3 gap-2">
              {themeOptions.map(({ value, label, icon: Icon }) => {
                const active = settings.theme === value;
                return (
                  <button
                    key={value}
                    type="button"
                    onClick={() => onChange({ ...settings, theme: value })}
                    className="flex cursor-pointer items-center justify-center gap-1.5 rounded-xl border px-3 py-2 text-xs font-medium transition-colors"
                    style={{
                      background: active ? 'var(--accent-soft)' : 'var(--bg-input)',
                      borderColor: active ? 'var(--accent)' : 'var(--border-color)',
                      color: active ? 'var(--accent)' : 'var(--text-primary)',
                    }}
                  >
                    <Icon className="h-3.5 w-3.5" />
                    {label}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Threads */}
          <div>
            <div className="mb-1 flex items-center justify-between">
              <span className="font-medium" style={{ color: 'var(--text-primary)' }}>
                {dict.settings.threads}
              </span>
              <span className="text-xs" style={{ color: 'var(--text-secondary)' }}>
                {settings.threads === 0
                  ? dict.settings.threadsAuto(Math.max(1, capabilities.cpuCount - 1))
                  : dict.settings.threadsCount(settings.threads)}
              </span>
            </div>
            <input
              type="range"
              min={0}
              max={Math.max(4, Math.min(capabilities.cpuCount, 16))}
              step={1}
              value={settings.threads}
              onChange={(e) => onChange({ ...settings, threads: Number(e.target.value) })}
              className="zippix-slider"
            />
            <div className="mt-1 flex justify-between text-[11px]" style={{ color: 'var(--text-muted)' }}>
              <span>{dict.settings.threadsAutoLabel}</span>
              <span>{Math.max(4, Math.min(capabilities.cpuCount, 16))}</span>
            </div>
          </div>

          {/* Preserve EXIF */}
          <label
            className="flex cursor-pointer items-center justify-between gap-3 rounded-xl border px-3.5 py-2.5"
            style={{ borderColor: 'var(--border-color)' }}
          >
            <div>
              <div className="font-medium" style={{ color: 'var(--text-primary)' }}>
                {dict.settings.preserveExif}
              </div>
              <div className="text-xs" style={{ color: 'var(--text-secondary)' }}>
                {dict.settings.preserveExifDesc}
              </div>
            </div>
            <input
              type="checkbox"
              checked={settings.preserveExif}
              onChange={(e) => onChange({ ...settings, preserveExif: e.target.checked })}
              className="h-4 w-4 shrink-0 accent-[var(--accent)]"
            />
          </label>

          {/* Preserve ICC */}
          <label
            className="flex cursor-pointer items-center justify-between gap-3 rounded-xl border px-3.5 py-2.5"
            style={{ borderColor: 'var(--border-color)' }}
          >
            <div>
              <div className="font-medium" style={{ color: 'var(--text-primary)' }}>
                {dict.settings.preserveIcc}
              </div>
              <div className="text-xs" style={{ color: 'var(--text-secondary)' }}>
                {dict.settings.preserveIccDesc}
              </div>
            </div>
            <input
              type="checkbox"
              checked={settings.preserveIcc}
              onChange={(e) => onChange({ ...settings, preserveIcc: e.target.checked })}
              className="h-4 w-4 shrink-0 accent-[var(--accent)]"
            />
          </label>

          {/* Software Updates */}
          <div
            className="space-y-2.5 rounded-xl border p-3.5"
            style={{ borderColor: 'var(--border-color)' }}
          >
            <div className="font-medium" style={{ color: 'var(--text-primary)' }}>
              {dict.settings.updates}
            </div>

            {isDesktop ? (
              <>
                <div className="flex items-center justify-between gap-2">
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5 text-xs">
                      <span style={{ color: 'var(--text-secondary)' }}>
                        {dict.settings.currentVersion}
                      </span>
                      <span
                        className="rounded px-1.5 py-0.5 font-mono text-[11px] font-medium"
                        style={{
                          background: 'var(--bg-subtle)',
                          color: 'var(--text-primary)',
                        }}
                      >
                        v{appVersion}
                      </span>
                    </div>

                    {updateState.status === 'up-to-date' && (
                      <div
                        className="mt-1 flex items-center gap-1 text-[11px]"
                        style={{ color: 'var(--success)' }}
                      >
                        <CheckCircle2 className="h-3 w-3 shrink-0" />
                        <span>{dict.settings.upToDate}</span>
                      </div>
                    )}
                    {updateState.status === 'error' && updateState.error && (
                      <div
                        className="mt-1 truncate text-[11px]"
                        style={{ color: 'var(--danger)' }}
                        title={updateState.error}
                      >
                        {dict.settings.checkFailed(updateState.error)}
                      </div>
                    )}
                  </div>

                  <button
                    type="button"
                    onClick={onCheckUpdate}
                    disabled={isChecking || updateState.status === 'installing'}
                    className="flex shrink-0 cursor-pointer items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)] disabled:cursor-not-allowed disabled:opacity-55"
                    style={{
                      borderColor: 'var(--border-color)',
                      color: 'var(--text-primary)',
                    }}
                  >
                    {isChecking ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <RefreshCw className="h-3.5 w-3.5" />
                    )}
                    {isChecking ? dict.settings.checking : dict.settings.checkNow}
                  </button>
                </div>

                {hasActionableUpdate && updateState.info && (
                  <div
                    className="flex items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-xs"
                    style={{
                      background:
                        updateState.status === 'ready'
                          ? 'var(--success-soft)'
                          : 'var(--accent-soft)',
                      color:
                        updateState.status === 'ready'
                          ? 'var(--success)'
                          : 'var(--accent)',
                    }}
                  >
                    <span className="truncate font-medium">
                      {updateState.status === 'ready'
                        ? dict.settings.readyBanner(updateState.info.version)
                        : updateState.status === 'downloading'
                          ? dict.settings.downloadingBanner(
                              updateState.info.version,
                              updateState.progress?.percent ?? null
                            )
                          : dict.settings.availableBanner(updateState.info.version)}
                    </span>
                    <button
                      type="button"
                      onClick={onOpenUpdateModal}
                      className="shrink-0 cursor-pointer rounded-md px-2 py-1 text-[11px] font-semibold text-white"
                      style={{
                        background:
                          updateState.status === 'ready'
                            ? 'var(--success)'
                            : 'var(--accent)',
                      }}
                    >
                      {updateState.status === 'ready'
                        ? dict.settings.restartToUpdate
                        : dict.settings.viewUpdate}
                    </button>
                  </div>
                )}

                <div
                  className="space-y-2 border-t pt-2.5"
                  style={{ borderColor: 'var(--border-color)' }}
                >
                  <label className="flex cursor-pointer items-center justify-between gap-2">
                    <span className="text-xs" style={{ color: 'var(--text-primary)' }}>
                      {dict.settings.autoCheck}
                    </span>
                    <input
                      type="checkbox"
                      checked={settings.autoCheckUpdate}
                      onChange={(e) =>
                        onChange({ ...settings, autoCheckUpdate: e.target.checked })
                      }
                      className="h-4 w-4 shrink-0 accent-[var(--accent)]"
                    />
                  </label>

                  <label
                    className={`flex items-center justify-between gap-2 ${
                      settings.autoCheckUpdate
                        ? 'cursor-pointer'
                        : 'cursor-not-allowed opacity-50'
                    }`}
                  >
                    <span className="text-xs" style={{ color: 'var(--text-primary)' }}>
                      {dict.settings.autoDownload}
                    </span>
                    <input
                      type="checkbox"
                      disabled={!settings.autoCheckUpdate}
                      checked={settings.autoDownloadUpdate}
                      onChange={(e) =>
                        onChange({ ...settings, autoDownloadUpdate: e.target.checked })
                      }
                      className="h-4 w-4 shrink-0 accent-[var(--accent)]"
                    />
                  </label>

                  {settings.skippedVersion && (
                    <div className="flex items-center justify-between pt-0.5 text-[11px]">
                      <span style={{ color: 'var(--text-muted)' }}>
                        {dict.settings.skippedVersion(settings.skippedVersion)}
                      </span>
                      <button
                        type="button"
                        onClick={() => onChange({ ...settings, skippedVersion: null })}
                        className="cursor-pointer font-medium hover:underline"
                        style={{ color: 'var(--accent)' }}
                      >
                        {dict.settings.unskip}
                      </button>
                    </div>
                  )}
                </div>
              </>
            ) : (
              <div className="flex items-center justify-between gap-2 text-xs">
                <span style={{ color: 'var(--text-secondary)' }}>
                  {dict.settings.webVersionLabel(appVersion)}
                </span>
                <button
                  type="button"
                  onClick={() => onOpenExternalUrl(RELEASES_URL)}
                  className="flex shrink-0 cursor-pointer items-center gap-1 font-medium hover:underline"
                  style={{ color: 'var(--accent)' }}
                >
                  <ExternalLink className="h-3 w-3" />
                  {dict.settings.desktopBuilds}
                </button>
              </div>
            )}
          </div>
        </div>

        <div
          className="mt-4 flex items-center justify-between border-t pt-3 text-xs"
          style={{ borderColor: 'var(--border-color)', color: 'var(--text-muted)' }}
        >
          <span>{dict.settings.footer(appVersion)}</span>
          <button
            type="button"
            onClick={() => onOpenExternalUrl(REPO_URL)}
            className="flex cursor-pointer items-center gap-1 transition-colors hover:text-[var(--text-primary)]"
          >
            GitHub
            <ExternalLink className="h-3 w-3" />
          </button>
        </div>
      </div>
    </div>
  );
}
