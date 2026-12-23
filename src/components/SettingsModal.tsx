import {
  CheckCircle2,
  ExternalLink,
  Loader2,
  Monitor,
  Moon,
  RefreshCw,
  Sun,
  X,
} from 'lucide-react';
import type {
  AppSettings,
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

const THEME_OPTIONS: Array<{ value: ThemeMode; label: string; icon: typeof Sun }> = [
  { value: 'light', label: '浅色', icon: Sun },
  { value: 'dark', label: '深色', icon: Moon },
  { value: 'system', label: '跟随系统', icon: Monitor },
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
  if (!open) return null;

  const isChecking = updateState.status === 'checking';
  const hasActionableUpdate =
    updateState.status === 'available' ||
    updateState.status === 'downloading' ||
    updateState.status === 'ready';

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
            设置
          </h2>
          <button
            type="button"
            onClick={onClose}
            className="flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg transition-colors hover:bg-[var(--bg-hover)]"
            style={{ color: 'var(--text-secondary)' }}
            aria-label="关闭"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-4 text-sm">
          {/* Theme */}
          <div>
            <div className="mb-1 font-medium" style={{ color: 'var(--text-primary)' }}>
              外观
            </div>
            <p className="mb-2 text-xs" style={{ color: 'var(--text-secondary)' }}>
              选择界面浅色、深色，或与系统设置一致。
            </p>
            <div className="grid grid-cols-3 gap-2">
              {THEME_OPTIONS.map(({ value, label, icon: Icon }) => {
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
                并发线程数
              </span>
              <span className="text-xs" style={{ color: 'var(--text-secondary)' }}>
                {settings.threads === 0
                  ? `自动（建议 ${Math.max(1, capabilities.cpuCount - 1)} 核）`
                  : `${settings.threads} 线程`}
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
              <span>自动</span>
              <span>{Math.max(4, Math.min(capabilities.cpuCount, 16))}</span>
            </div>
          </div>

          {/* Preserve EXIF */}
          <label
            className="flex cursor-pointer items-center justify-between rounded-xl border px-3.5 py-2.5"
            style={{ borderColor: 'var(--border-color)' }}
          >
            <div>
              <div className="font-medium" style={{ color: 'var(--text-primary)' }}>
                保留 EXIF 元数据
              </div>
              <div className="text-xs" style={{ color: 'var(--text-secondary)' }}>
                默认移除拍摄信息以进一步减小体积（方向会自动扶正）
              </div>
            </div>
            <input
              type="checkbox"
              checked={settings.preserveExif}
              onChange={(e) => onChange({ ...settings, preserveExif: e.target.checked })}
              className="h-4 w-4 shrink-0 accent-[var(--accent)]"
            />
          </label>

          {/* Software Updates */}
          <div
            className="space-y-2.5 rounded-xl border p-3.5"
            style={{ borderColor: 'var(--border-color)' }}
          >
            <div className="font-medium" style={{ color: 'var(--text-primary)' }}>
              软件更新
            </div>

            {isDesktop ? (
              <>
                <div className="flex items-center justify-between gap-2">
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5 text-xs">
                      <span style={{ color: 'var(--text-secondary)' }}>当前版本</span>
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
                        <span>已是最新版本</span>
                      </div>
                    )}
                    {updateState.status === 'error' && updateState.error && (
                      <div
                        className="mt-1 truncate text-[11px]"
                        style={{ color: 'var(--danger)' }}
                        title={updateState.error}
                      >
                        检查失败：{updateState.error}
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
                    {isChecking ? '检查中…' : '检查更新'}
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
                        ? `v${updateState.info.version} 已下载就绪`
                        : updateState.status === 'downloading'
                          ? `正在下载 v${updateState.info.version}${
                              updateState.progress?.percent != null
                                ? `（${updateState.progress.percent}%）`
                                : '…'
                            }`
                          : `发现新版本 v${updateState.info.version}`}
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
                      {updateState.status === 'ready' ? '立即重启更新' : '查看更新'}
                    </button>
                  </div>
                )}

                <div
                  className="space-y-2 border-t pt-2.5"
                  style={{ borderColor: 'var(--border-color)' }}
                >
                  <label className="flex cursor-pointer items-center justify-between gap-2">
                    <span className="text-xs" style={{ color: 'var(--text-primary)' }}>
                      启动时自动检查更新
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
                      发现新版本后自动静默下载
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
                        已跳过版本 v{settings.skippedVersion}
                      </span>
                      <button
                        type="button"
                        onClick={() => onChange({ ...settings, skippedVersion: null })}
                        className="cursor-pointer font-medium hover:underline"
                        style={{ color: 'var(--accent)' }}
                      >
                        取消跳过
                      </button>
                    </div>
                  )}
                </div>
              </>
            ) : (
              <div className="flex items-center justify-between gap-2 text-xs">
                <span style={{ color: 'var(--text-secondary)' }}>
                  当前版本{' '}
                  <span className="font-mono" style={{ color: 'var(--text-primary)' }}>
                    v{appVersion}
                  </span>
                  （网页版 PWA 自动更新）
                </span>
                <button
                  type="button"
                  onClick={() => onOpenExternalUrl(RELEASES_URL)}
                  className="flex shrink-0 cursor-pointer items-center gap-1 font-medium hover:underline"
                  style={{ color: 'var(--accent)' }}
                >
                  <ExternalLink className="h-3 w-3" />
                  桌面版
                </button>
              </div>
            )}
          </div>
        </div>

        <div
          className="mt-4 flex items-center justify-between border-t pt-3 text-xs"
          style={{ borderColor: 'var(--border-color)', color: 'var(--text-muted)' }}
        >
          <span>Zippix 疾压 v{appVersion} · GPL-3.0 开源</span>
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
