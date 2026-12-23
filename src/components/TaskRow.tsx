import React from 'react';
import {
  CheckCircle2,
  Download,
  Eye,
  FolderOpen,
  Loader2,
  RefreshCw,
  X,
} from 'lucide-react';
import type { ImageTask } from '../types';
import { formatBytes, formatLabel, formatRatio } from '../utils/format';

interface TaskRowProps {
  task: ImageTask;
  isDesktop: boolean;
  isRunning: boolean;
  onCompare: (task: ImageTask) => void;
  onReveal: (path: string) => void;
  onDownload: (task: ImageTask) => void;
  onRecompress: (task: ImageTask) => void;
  onRemove: (id: string) => void;
}

export const TaskRow = React.memo(function TaskRow({
  task,
  isDesktop,
  isRunning,
  onCompare,
  onReveal,
  onDownload,
  onRecompress,
  onRemove,
}: TaskRowProps) {
  const ratio =
    task.outputSize != null
      ? formatRatio(task.originalSize, task.outputSize)
      : null;
  const canCompare =
    (task.status === 'done' || task.status === 'skipped') &&
    ((isDesktop && task.sourcePath && task.outputPath) ||
      (!isDesktop && task.file && task.outputBytes));

  return (
    <div
      className="flex items-center gap-3 rounded-xl border px-3 py-2 transition-colors"
      style={{
        background: 'var(--bg-surface)',
        borderColor: 'var(--border-color)',
      }}
    >
      {/* Thumbnail */}
      <div
        className="flex h-10 w-10 shrink-0 items-center justify-center overflow-hidden rounded-lg border checkerboard"
        style={{ borderColor: 'var(--border-color)' }}
      >
        {task.thumbnailUrl ? (
          <img
            src={task.thumbnailUrl}
            alt=""
            className="h-full w-full object-cover"
            draggable={false}
          />
        ) : (
          <span
            className="text-[10px] font-semibold uppercase"
            style={{ color: 'var(--text-muted)' }}
          >
            {formatLabel(task.inputFormat)}
          </span>
        )}
      </div>

      {/* Name & meta */}
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <span className="truncate text-sm font-medium">{task.name}</span>
          {task.outputFormat && task.outputFormat !== task.inputFormat && (
            <span
              className="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium"
              style={{
                background: 'var(--accent-soft)',
                color: 'var(--accent)',
              }}
            >
              {formatLabel(task.inputFormat)} → {formatLabel(task.outputFormat)}
            </span>
          )}
        </div>
        <div
          className="mt-0.5 flex flex-wrap items-center gap-2 text-xs"
          style={{ color: 'var(--text-secondary)' }}
        >
          <span>{formatBytes(task.originalSize)}</span>
          {task.outputSize != null && (
            <>
              <span>→</span>
              <span
                className="font-medium"
                style={{ color: 'var(--text-primary)' }}
              >
                {formatBytes(task.outputSize)}
              </span>
            </>
          )}
          {task.outputWidth && task.outputHeight && (
            <span style={{ color: 'var(--text-muted)' }}>
              {task.outputWidth}×{task.outputHeight}
            </span>
          )}
          {task.elapsedMs != null && (
            <span style={{ color: 'var(--text-muted)' }}>
              {task.elapsedMs} ms
            </span>
          )}
          {task.note && (
            <span style={{ color: 'var(--warning)' }}>{task.note}</span>
          )}
          {task.error && (
            <span className="truncate" style={{ color: 'var(--danger)' }}>
              {task.error}
            </span>
          )}
        </div>
      </div>

      {/* Status badge */}
      <div className="flex shrink-0 items-center gap-2">
        {task.status === 'processing' && (
          <Loader2
            className="h-4 w-4 animate-spin"
            style={{ color: 'var(--accent)' }}
          />
        )}
        {task.status === 'pending' && (
          <span className="text-xs" style={{ color: 'var(--text-muted)' }}>
            等待中
          </span>
        )}
        {task.status === 'cancelled' && (
          <span className="text-xs" style={{ color: 'var(--text-muted)' }}>
            已取消
          </span>
        )}
        {task.status === 'skipped' && (
          <span
            className="rounded-full px-2 py-0.5 text-[11px] font-medium"
            style={{
              background: 'var(--bg-subtle)',
              color: 'var(--text-secondary)',
            }}
          >
            已是最优
          </span>
        )}
        {task.status === 'done' && ratio && (
          <span
            className="flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-semibold"
            style={{
              background: ratio.saved
                ? 'var(--success-soft)'
                : 'var(--bg-subtle)',
              color: ratio.saved
                ? 'var(--success)'
                : 'var(--text-secondary)',
            }}
          >
            <CheckCircle2 className="h-3 w-3" />
            {ratio.label}
          </span>
        )}
        {task.status === 'error' && (
          <span
            className="rounded-full px-2 py-0.5 text-[11px] font-medium"
            style={{
              background: 'var(--danger-soft)',
              color: 'var(--danger)',
            }}
          >
            失败
          </span>
        )}
      </div>

      {/* Row actions */}
      <div className="flex shrink-0 items-center gap-1">
        {canCompare && (
          <button
            type="button"
            onClick={() => onCompare(task)}
            title="前后对比"
            className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg transition-colors hover:bg-[var(--bg-hover)]"
            style={{ color: 'var(--text-secondary)' }}
          >
            <Eye className="h-3.5 w-3.5" />
          </button>
        )}
        {isDesktop && task.outputPath && (
          <button
            type="button"
            onClick={() => onReveal(task.outputPath!)}
            title="在文件夹中显示"
            className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg transition-colors hover:bg-[var(--bg-hover)]"
            style={{ color: 'var(--text-secondary)' }}
          >
            <FolderOpen className="h-3.5 w-3.5" />
          </button>
        )}
        {!isDesktop && task.outputBytes && task.outputFormat && (
          <button
            type="button"
            onClick={() => onDownload(task)}
            title="下载"
            className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg transition-colors hover:bg-[var(--bg-hover)]"
            style={{ color: 'var(--text-secondary)' }}
          >
            <Download className="h-3.5 w-3.5" />
          </button>
        )}
        <button
          type="button"
          onClick={() => onRecompress(task)}
          disabled={isRunning}
          title="再次压缩"
          className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg transition-colors hover:bg-[var(--bg-hover)] disabled:opacity-40"
          style={{ color: 'var(--text-secondary)' }}
        >
          <RefreshCw className="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          onClick={() => onRemove(task.id)}
          title="移除"
          className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg transition-colors hover:bg-[var(--bg-hover)]"
          style={{ color: 'var(--text-secondary)' }}
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>
    </div>
  );
});
