import { useState } from 'react';
import { X, ArrowLeftRight } from 'lucide-react';
import type { ImageTask, PreviewData } from '../types';
import { formatBytes, formatLabel, formatRatio } from '../utils/format';

interface CompareModalProps {
  task: ImageTask | null;
  preview: PreviewData | null;
  loading: boolean;
  onClose: () => void;
}

export function CompareModal({ task, preview, loading, onClose }: CompareModalProps) {
  const [split, setSplit] = useState(50);

  if (!task) return null;

  const ratio =
    task.outputSize != null ? formatRatio(task.originalSize, task.outputSize) : null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-5 backdrop-blur-[2px]"
      onClick={onClose}
    >
      <div
        className="flex h-[82vh] w-full max-w-4xl flex-col overflow-hidden rounded-2xl border"
        style={{
          background: 'var(--bg-surface)',
          borderColor: 'var(--border-color)',
          boxShadow: 'var(--shadow-modal)',
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="flex items-center justify-between border-b px-5 py-3"
          style={{ borderColor: 'var(--border-color)' }}
        >
          <div className="min-w-0">
            <div className="truncate text-sm font-semibold" style={{ color: 'var(--text-primary)' }}>
              {task.name}
            </div>
            <div className="mt-0.5 flex flex-wrap items-center gap-2 text-xs" style={{ color: 'var(--text-secondary)' }}>
              <span>
                {formatLabel(task.inputFormat)} {formatBytes(task.originalSize)}
              </span>
              {task.outputFormat && task.outputSize != null && (
                <>
                  <span>→</span>
                  <span>
                    {formatLabel(task.outputFormat)} {formatBytes(task.outputSize)}
                  </span>
                </>
              )}
              {ratio && (
                <span
                  className="rounded-full px-1.5 py-0.5 text-[11px] font-medium"
                  style={{
                    background: ratio.saved ? 'var(--success-soft)' : 'var(--bg-subtle)',
                    color: ratio.saved ? 'var(--success)' : 'var(--text-secondary)',
                  }}
                >
                  {ratio.label}
                </span>
              )}
              {task.outputWidth && task.outputHeight && (
                <span>
                  {task.outputWidth} × {task.outputHeight}
                </span>
              )}
              {task.elapsedMs != null && <span>{task.elapsedMs} ms</span>}
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg hover:bg-[var(--bg-hover)]"
            style={{ color: 'var(--text-secondary)' }}
            aria-label="关闭"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="relative flex flex-1 items-center justify-center overflow-hidden p-4 checkerboard">
          {loading || !preview ? (
            <div className="text-sm" style={{ color: 'var(--text-secondary)' }}>
              正在生成预览…
            </div>
          ) : (
            <div className="relative h-full w-full select-none overflow-hidden rounded-xl">
              {/* Compressed image (right / base) */}
              <img
                src={preview.compressedUrl}
                alt="压缩后"
                draggable={false}
                className="absolute inset-0 h-full w-full object-contain"
              />
              {/* Original image (left / clipped) */}
              <div
                className="absolute inset-0 overflow-hidden"
                style={{ clipPath: `inset(0 ${100 - split}% 0 0)` }}
              >
                <img
                  src={preview.originalUrl}
                  alt="原图"
                  draggable={false}
                  className="h-full w-full object-contain"
                />
              </div>

              {/* Badges */}
              <div className="pointer-events-none absolute top-3 left-3 rounded-md bg-black/60 px-2 py-1 text-xs font-medium text-white">
                原图 · {formatBytes(task.originalSize)}
              </div>
              <div className="pointer-events-none absolute top-3 right-3 rounded-md bg-black/60 px-2 py-1 text-xs font-medium text-white">
                压缩后 · {task.outputSize != null ? formatBytes(task.outputSize) : '-'}
              </div>

              {/* Divider */}
              <div
                className="pointer-events-none absolute inset-y-0 w-0.5 bg-white shadow-[0_0_8px_rgba(0,0,0,0.5)]"
                style={{ left: `${split}%` }}
              >
                <div className="absolute top-1/2 left-1/2 flex h-9 w-9 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border border-white/70 bg-black/65 text-white shadow-lg">
                  <ArrowLeftRight className="h-4 w-4" />
                </div>
              </div>

              {/* Interactive range overlay */}
              <input
                type="range"
                min={0}
                max={100}
                value={split}
                onChange={(e) => setSplit(Number(e.target.value))}
                aria-label="左右对比滑块"
                className="absolute inset-0 h-full w-full cursor-ew-resize opacity-0"
              />
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
