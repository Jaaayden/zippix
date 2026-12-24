import { useState } from 'react';
import {
  AlertTriangle,
  FastForward,
  FolderOpen,
  HardDrive,
  Image as ImageIcon,
  MoveHorizontal,
  MoveVertical,
} from 'lucide-react';
import { useI18n } from '../i18n';
import type {
  CompressSettings,
  PlatformCapabilities,
  TargetFormat,
} from '../types';
import { buildOutputFileName, formatLabel } from '../utils/format';

const TARGET_FORMAT_VALUES: TargetFormat[] = [
  'original',
  'webp',
  'avif',
  'png',
  'jpeg',
  'heic',
];

interface CompressControlPanelProps {
  isDesktop: boolean;
  capabilities: PlatformCapabilities;
  compressSettings: CompressSettings;
  onCompressSettingsChange: (
    updater: (prev: CompressSettings) => CompressSettings
  ) => void;
  suffix: string;
  onSuffixChange: (nextSuffix: string) => void;
  onChooseCustomDir: () => void;
}

export function CompressControlPanel({
  isDesktop,
  capabilities,
  compressSettings,
  onCompressSettingsChange,
  suffix,
  onSuffixChange,
  onChooseCustomDir,
}: CompressControlPanelProps) {
  const { dict } = useI18n();
  const [sliderHover, setSliderHover] = useState(false);

  const sliderPercent = (compressSettings.strength / 10) * 100;

  return (
    <footer
      className="shrink-0 border-t"
      style={{
        background: 'var(--bg-control)',
        borderColor: 'var(--border-color)',
      }}
    >
      {/* Row 1: Resize + Compression mode */}
      <div
        className="grid min-h-[108px] grid-cols-[290px_1fr] border-b"
        style={{ borderColor: 'var(--border-color)' }}
      >
        {/* Resize */}
        <div
          className="space-y-2 border-r px-4 py-3 text-xs"
          style={{ borderColor: 'var(--border-color)' }}
        >
          <div className="flex items-center gap-2">
            <span
              className="flex w-14 shrink-0 items-center gap-1 whitespace-nowrap"
              style={{ color: 'var(--text-secondary)' }}
            >
              <MoveHorizontal className="h-3.5 w-3.5 shrink-0" />
              {dict.controls.width}
            </span>
            <input
              type="number"
              min={1}
              max={65535}
              placeholder={dict.controls.auto}
              value={compressSettings.width}
              onChange={(e) =>
                onCompressSettingsChange((s) => ({ ...s, width: e.target.value }))
              }
              className="h-7 w-full rounded-md border px-2.5 text-xs outline-none focus:border-[var(--accent)]"
              style={{
                background: 'var(--bg-input)',
                borderColor: 'var(--border-color)',
                color: 'var(--text-primary)',
              }}
            />
          </div>

          <div className="flex items-center gap-2">
            <span
              className="flex w-14 shrink-0 items-center gap-1 whitespace-nowrap"
              style={{ color: 'var(--text-secondary)' }}
            >
              <MoveVertical className="h-3.5 w-3.5 shrink-0" />
              {dict.controls.height}
            </span>
            <input
              type="number"
              min={1}
              max={65535}
              placeholder={dict.controls.auto}
              value={compressSettings.height}
              onChange={(e) =>
                onCompressSettingsChange((s) => ({ ...s, height: e.target.value }))
              }
              className="h-7 w-full rounded-md border px-2.5 text-xs outline-none focus:border-[var(--accent)]"
              style={{
                background: 'var(--bg-input)',
                borderColor: 'var(--border-color)',
                color: 'var(--text-primary)',
              }}
            />
          </div>

          <div className="flex items-center gap-3 pt-0.5">
            <label className="flex cursor-pointer items-center gap-1.5 whitespace-nowrap">
              <input
                type="checkbox"
                checked={compressSettings.keepAspectRatio}
                onChange={(e) =>
                  onCompressSettingsChange((s) => ({
                    ...s,
                    keepAspectRatio: e.target.checked,
                  }))
                }
                className="h-3.5 w-3.5 accent-[var(--accent)]"
              />
              <span>{dict.controls.keepAspect}</span>
            </label>

            <label
              className={`flex items-center gap-1 whitespace-nowrap ${
                compressSettings.keepAspectRatio
                  ? 'cursor-not-allowed opacity-45'
                  : 'cursor-pointer'
              }`}
            >
              <input
                type="radio"
                name="resizeMode"
                className="zippix-radio h-3.5 w-3.5"
                disabled={compressSettings.keepAspectRatio}
                checked={compressSettings.resizeMode === 'stretch'}
                onChange={() =>
                  onCompressSettingsChange((s) => ({ ...s, resizeMode: 'stretch' }))
                }
              />
              <span>{dict.controls.stretch}</span>
            </label>

            <label
              className={`flex items-center gap-1 whitespace-nowrap ${
                compressSettings.keepAspectRatio
                  ? 'cursor-not-allowed opacity-45'
                  : 'cursor-pointer'
              }`}
            >
              <input
                type="radio"
                name="resizeMode"
                className="zippix-radio h-3.5 w-3.5"
                disabled={compressSettings.keepAspectRatio}
                checked={compressSettings.resizeMode === 'crop'}
                onChange={() =>
                  onCompressSettingsChange((s) => ({ ...s, resizeMode: 'crop' }))
                }
              />
              <span>{dict.controls.crop}</span>
            </label>
          </div>
        </div>

        {/* Compression Strength / Target Size */}
        <div className="flex flex-col justify-center gap-3 px-5 py-3 text-xs">
          <div className="flex items-center gap-5">
            <label className="flex cursor-pointer items-center gap-1.5 whitespace-nowrap font-medium">
              <input
                type="radio"
                name="compressionKind"
                className="zippix-radio"
                checked={compressSettings.compressionKind === 'strength'}
                onChange={() =>
                  onCompressSettingsChange((s) => ({
                    ...s,
                    compressionKind: 'strength',
                  }))
                }
              />
              <FastForward
                className="h-3.5 w-3.5"
                style={{ color: 'var(--text-secondary)' }}
              />
              <span>{dict.controls.strength}</span>
            </label>

            <label className="flex cursor-pointer items-center gap-1.5 whitespace-nowrap font-medium">
              <input
                type="radio"
                name="compressionKind"
                className="zippix-radio"
                checked={compressSettings.compressionKind === 'targetSize'}
                onChange={() =>
                  onCompressSettingsChange((s) => ({
                    ...s,
                    compressionKind: 'targetSize',
                  }))
                }
              />
              <HardDrive
                className="h-3.5 w-3.5"
                style={{ color: 'var(--text-secondary)' }}
              />
              <span>{dict.controls.targetSize}</span>
            </label>

            {compressSettings.compressionKind === 'strength' &&
              (() => {
                const s = compressSettings.strength;
                const hint =
                  s === 0
                    ? { text: dict.controls.strengthHintLossless, accent: true }
                    : s <= 2
                      ? { text: dict.controls.strengthHintVisual, accent: true }
                      : s <= 5
                        ? { text: dict.controls.strengthHintBalanced, accent: false }
                        : { text: dict.controls.strengthHintHigh, accent: false };
                return (
                  <span
                    className="whitespace-nowrap rounded-full px-2 py-0.5 text-[11px] font-medium"
                    style={{
                      background: hint.accent
                        ? 'var(--accent-soft)'
                        : 'var(--bg-subtle)',
                      color: hint.accent
                        ? 'var(--accent)'
                        : 'var(--text-secondary)',
                    }}
                  >
                    {hint.text}
                  </span>
                );
              })()}
          </div>

          {compressSettings.compressionKind === 'strength' ? (
            <div className="relative pt-1">
              {sliderHover && (
                <div
                  className="pointer-events-none absolute -top-6 -translate-x-1/2 rounded-md bg-neutral-900 px-2 py-0.5 text-[11px] font-medium text-white shadow"
                  style={{
                    left: `calc(${sliderPercent}% + ${(0.5 - compressSettings.strength / 10) * 16}px)`,
                  }}
                >
                  {compressSettings.strength}
                </div>
              )}
              <input
                type="range"
                min={0}
                max={10}
                step={1}
                value={compressSettings.strength}
                onMouseEnter={() => setSliderHover(true)}
                onMouseLeave={() => setSliderHover(false)}
                onFocus={() => setSliderHover(true)}
                onBlur={() => setSliderHover(false)}
                onChange={(e) =>
                  onCompressSettingsChange((s) => ({
                    ...s,
                    strength: Number(e.target.value),
                  }))
                }
                className="zippix-slider"
                style={{
                  background: `linear-gradient(to right, var(--accent) 0%, var(--accent) ${sliderPercent}%, var(--border-color) ${sliderPercent}%, var(--border-color) 100%)`,
                }}
              />
              <div
                className="mt-1.5 flex justify-between px-0.5 text-[11px]"
                style={{ color: 'var(--text-muted)' }}
              >
                {[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10].map((n) => (
                  <button
                    key={n}
                    type="button"
                    onClick={() =>
                      onCompressSettingsChange((s) => ({ ...s, strength: n }))
                    }
                    className="cursor-pointer transition-colors hover:text-[var(--text-primary)]"
                    style={{
                      color:
                        compressSettings.strength === n
                          ? 'var(--text-primary)'
                          : undefined,
                      fontWeight: compressSettings.strength === n ? 600 : 400,
                    }}
                  >
                    {n}
                  </button>
                ))}
              </div>
            </div>
          ) : (
            <div className="flex items-center gap-2">
              <span style={{ color: 'var(--text-secondary)' }}>
                {dict.controls.maxSizePrefix}
              </span>
              <input
                type="number"
                min={1}
                max={100000}
                value={compressSettings.targetSizeValue}
                onChange={(e) =>
                  onCompressSettingsChange((s) => ({
                    ...s,
                    targetSizeValue: Math.max(1, Number(e.target.value) || 1),
                  }))
                }
                className="h-7 w-28 rounded-md border px-2.5 text-xs outline-none focus:border-[var(--accent)]"
                style={{
                  background: 'var(--bg-input)',
                  borderColor: 'var(--border-color)',
                  color: 'var(--text-primary)',
                }}
              />
              <select
                value={compressSettings.targetSizeUnit}
                onChange={(e) =>
                  onCompressSettingsChange((s) => ({
                    ...s,
                    targetSizeUnit: e.target.value as 'KB' | 'MB',
                  }))
                }
                className="h-7 rounded-md border px-2 text-xs outline-none focus:border-[var(--accent)]"
                style={{
                  background: 'var(--bg-input)',
                  borderColor: 'var(--border-color)',
                  color: 'var(--text-primary)',
                }}
              >
                <option value="KB">KB</option>
                <option value="MB">MB</option>
              </select>
              <span className="truncate" style={{ color: 'var(--text-muted)' }}>
                {dict.controls.targetSizeHint}
              </span>
            </div>
          )}
        </div>
      </div>

      {/* Row 2: Target format + Output path */}
      <div className="space-y-2.5 px-4 py-3 text-xs">
        <div className="flex flex-wrap items-center gap-4">
          <span
            className="flex w-20 shrink-0 items-center gap-1.5 whitespace-nowrap"
            style={{ color: 'var(--text-secondary)' }}
          >
            <ImageIcon className="h-3.5 w-3.5 shrink-0" />
            {dict.controls.targetFormat}
          </span>
          <div className="flex flex-wrap items-center gap-4">
            {TARGET_FORMAT_VALUES.map((value) => {
              const disabled = value === 'heic' && !capabilities.heicEncode;
              return (
                <label
                  key={value}
                  title={
                    disabled
                      ? isDesktop
                        ? dict.controls.heicDisabledDesktop
                        : dict.controls.heicDisabledWeb
                      : undefined
                  }
                  className={`flex items-center gap-1.5 whitespace-nowrap ${
                    disabled ? 'cursor-not-allowed opacity-45' : 'cursor-pointer'
                  }`}
                >
                  <input
                    type="radio"
                    name="targetFormat"
                    className="zippix-radio"
                    disabled={disabled}
                    checked={compressSettings.targetFormat === value}
                    onChange={() =>
                      onCompressSettingsChange((s) => ({
                        ...s,
                        targetFormat: value,
                      }))
                    }
                  />
                  <span>{formatLabel(value, dict.controls.originalFormat)}</span>
                </label>
              );
            })}
          </div>
        </div>

        <div className="flex h-7 flex-nowrap items-center gap-4">
          <span
            className="flex w-20 shrink-0 items-center gap-1.5 whitespace-nowrap"
            style={{ color: 'var(--text-secondary)' }}
          >
            <FolderOpen className="h-3.5 w-3.5 shrink-0" />
            {isDesktop ? dict.controls.outputPath : dict.controls.outputMode}
          </span>

          {isDesktop ? (
            <div className="flex min-w-0 flex-1 flex-nowrap items-center gap-4">
              <label className="flex h-6 shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap">
                <input
                  type="radio"
                  name="saveMode"
                  className="zippix-radio"
                  checked={compressSettings.saveMode === 'originalDir'}
                  onChange={() =>
                    onCompressSettingsChange((s) => ({
                      ...s,
                      saveMode: 'originalDir',
                    }))
                  }
                />
                <span>{dict.controls.originalDir}</span>
              </label>

              <label className="flex h-6 shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap">
                <input
                  type="radio"
                  name="saveMode"
                  className="zippix-radio"
                  checked={compressSettings.saveMode === 'overwrite'}
                  onChange={() =>
                    onCompressSettingsChange((s) => ({
                      ...s,
                      saveMode: 'overwrite',
                    }))
                  }
                />
                <span>{dict.controls.overwrite}</span>
              </label>

              <label className="flex h-6 shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap">
                <input
                  type="radio"
                  name="saveMode"
                  className="zippix-radio"
                  checked={compressSettings.saveMode === 'customDir'}
                  onChange={() => {
                    if (!compressSettings.customDir) {
                      onChooseCustomDir();
                    } else {
                      onCompressSettingsChange((s) => ({
                        ...s,
                        saveMode: 'customDir',
                      }))
                    }
                  }}
                />
                <span>{dict.controls.customDir}</span>
              </label>

              <span
                className="h-4 w-px shrink-0"
                style={{ background: 'var(--border-color)' }}
                aria-hidden="true"
              />

              {compressSettings.saveMode === 'originalDir' && (
                <label
                  className="flex h-6 shrink-0 items-center gap-1.5 whitespace-nowrap"
                  title={dict.controls.suffixExample(
                    buildOutputFileName('photo.png', suffix, 'webp', false)
                  )}
                >
                  <span style={{ color: 'var(--text-secondary)' }}>
                    {dict.controls.suffix}
                  </span>
                  <input
                    type="text"
                    value={suffix}
                    onChange={(e) => onSuffixChange(e.target.value)}
                    placeholder="-zippix"
                    className="h-6 w-20 rounded-md border px-2 font-mono text-[11px] outline-none focus:border-[var(--accent)]"
                    style={{
                      background: 'var(--bg-input)',
                      borderColor: 'var(--border-color)',
                      color: 'var(--text-primary)',
                    }}
                  />
                </label>
              )}

              {compressSettings.saveMode === 'overwrite' && (
                <span
                  className="inline-flex h-6 min-w-0 items-center gap-1.5 truncate rounded-md px-2 text-[11px] font-medium"
                  style={{
                    background: 'var(--warning-soft)',
                    color: 'var(--warning)',
                  }}
                  title={dict.controls.overwriteWarnTitle}
                >
                  <AlertTriangle className="h-3 w-3 shrink-0" />
                  <span className="truncate">{dict.controls.overwriteWarn}</span>
                </span>
              )}

              {compressSettings.saveMode === 'customDir' && (
                <div className="flex h-6 min-w-0 items-center gap-2.5">
                  <button
                    type="button"
                    onClick={onChooseCustomDir}
                    className="h-6 max-w-[160px] shrink cursor-pointer truncate rounded-md border px-2 text-[11px] hover:bg-[var(--bg-hover)]"
                    style={{
                      borderColor: 'var(--border-color)',
                      color: 'var(--text-secondary)',
                    }}
                    title={
                      compressSettings.customDir || dict.controls.clickToChooseDir
                    }
                  >
                    {compressSettings.customDir || dict.controls.chooseDir}
                  </button>
                  <label
                    className="flex h-6 shrink-0 items-center gap-1.5 whitespace-nowrap"
                    title={dict.controls.suffixExample(
                      buildOutputFileName('photo.png', suffix, 'webp', false)
                    )}
                  >
                    <span style={{ color: 'var(--text-secondary)' }}>
                      {dict.controls.suffix}
                    </span>
                    <input
                      type="text"
                      value={suffix}
                      onChange={(e) => onSuffixChange(e.target.value)}
                      placeholder="-zippix"
                      className="h-6 w-20 rounded-md border px-2 font-mono text-[11px] outline-none focus:border-[var(--accent)]"
                      style={{
                        background: 'var(--bg-input)',
                        borderColor: 'var(--border-color)',
                        color: 'var(--text-primary)',
                      }}
                    />
                  </label>
                </div>
              )}
            </div>
          ) : (
            <div className="flex min-w-0 flex-1 flex-nowrap items-center gap-4">
              <label className="flex h-6 shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap">
                <input
                  type="radio"
                  name="webSaveMode"
                  className="zippix-radio"
                  checked={compressSettings.webSaveMode === 'download'}
                  onChange={() =>
                    onCompressSettingsChange((s) => ({
                      ...s,
                      webSaveMode: 'download',
                    }))
                  }
                />
                <span>{dict.controls.webDownload}</span>
              </label>

              <label
                className={`flex h-6 shrink-0 items-center gap-1.5 whitespace-nowrap ${
                  capabilities.supportsDirectoryPicker
                    ? 'cursor-pointer'
                    : 'cursor-not-allowed opacity-45'
                }`}
                title={
                  capabilities.supportsDirectoryPicker
                    ? dict.controls.webDirectoryTitle
                    : dict.controls.webDirectoryUnsupported
                }
              >
                <input
                  type="radio"
                  name="webSaveMode"
                  className="zippix-radio"
                  disabled={!capabilities.supportsDirectoryPicker}
                  checked={compressSettings.webSaveMode === 'directory'}
                  onChange={onChooseCustomDir}
                />
                <span>
                  {dict.controls.webDirectory}
                  {compressSettings.webSaveMode === 'directory' &&
                    compressSettings.customDir &&
                    ` (${compressSettings.customDir})`}
                </span>
              </label>

              <label
                className="flex h-6 shrink-0 cursor-not-allowed items-center gap-1.5 whitespace-nowrap opacity-45"
                title={dict.controls.webOverwriteDisabledTitle}
              >
                <input
                  type="radio"
                  name="webSaveMode"
                  className="zippix-radio"
                  disabled
                  checked={false}
                  readOnly
                />
                <span>{dict.controls.webOverwriteDisabled}</span>
              </label>

              <span
                className="h-4 w-px shrink-0"
                style={{ background: 'var(--border-color)' }}
                aria-hidden="true"
              />

              <label
                className="flex h-6 shrink-0 items-center gap-1.5 whitespace-nowrap"
                title={dict.controls.suffixExample(
                  buildOutputFileName('photo.png', suffix, 'webp', false)
                )}
              >
                <span style={{ color: 'var(--text-secondary)' }}>
                  {dict.controls.suffix}
                </span>
                <input
                  type="text"
                  value={suffix}
                  onChange={(e) => onSuffixChange(e.target.value)}
                  placeholder="-zippix"
                  className="h-6 w-20 rounded-md border px-2 font-mono text-[11px] outline-none focus:border-[var(--accent)]"
                  style={{
                    background: 'var(--bg-input)',
                    borderColor: 'var(--border-color)',
                    color: 'var(--text-primary)',
                  }}
                />
              </label>
            </div>
          )}
        </div>
      </div>
    </footer>
  );
}
