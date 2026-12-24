import React, { useEffect, useState } from 'react';
import {
  CheckCircle2,
  Download,
  Eye,
  FolderOpen,
  Loader2,
  RefreshCw,
  X,
} from 'lucide-react';
import { localizeNote, useI18n } from '../i18n';
import type { ImageTask } from '../types';
import { formatBytes, formatLabel, formatRatio } from '../utils/format';

export const TASK_ROW_HEIGHT = 60;

function extractRelativeDir(relativePath?: string): string | null {
  if (!relativePath) return null;
  const normalized = relativePath.replace(/\\/g, '/');
  const slash = normalized.lastIndexOf('/');
  if (slash <= 0) return null;
  return normalized.slice(0, slash);
}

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
  const { dict } = useI18n();
  const [thumbFailed, setThumbFailed] = useState(false);

  useEffect(() => {
    setThumbFailed(false);
  }, [task.thumbnailUrl]);
  const ratio =
    task.outputSize != null
      ? formatRatio(task.originalSize, task.outputSize)
      : null;
  const canCompare =
    (task.status === 'done' || task.status === 'skipped') &&
    ((isDesktop && task.sourcePath && task.outputPath) ||
      (!isDesktop && task.file && task.outputBytes));
  const noteText = localizeNote(task.note, dict);
  const relativeDir = extractRelativeDir(task.relativePath);

  return (
    <div
      className="flex h-[60px] items-center gap-3 rounded-xl border px-3 transition-colors"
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
        {task.thumbnailUrl && !thumbFailed ? (
          <img
            src={task.thumbnailUrl}
            alt=""
            onError={() => setThumbFailed(true)}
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
        <div
          className="flex items-center gap-2"
          title={task.relativePath || task.sourcePath || task.name}
        >
          <span className="truncate text-sm font-medium">{task.name}</span>
          {relativeDir && (
            <span
              className="max-w-[40%] shrink truncate rounded px-1.5 py-0.5 text-[10px]"
              style={{
                background: 'var(--bg-subtle)',
                color: 'var(--text-muted)',
              }}
            >
              {relativeDir}
            </span>
          )}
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
          className="mt-0.5 flex items-center gap-2 overflow-hidden whitespace-nowrap text-xs"
          style={{ color: 'var(--text-secondary)' }}
        >
          <span className="shrink-0">{formatBytes(task.originalSize)}</span>
          {task.outputSize != null && (
            <>
              <span className="shrink-0">→</span>
              <span
                className="shrink-0 font-medium"
                style={{ color: 'var(--text-primary)' }}
              >
                {formatBytes(task.outputSize)}
              </span>
            </>
          )}
          {task.outputWidth && task.outputHeight && (
            <span className="shrink-0" style={{ color: 'var(--text-muted)' }}>
              {task.outputWidth}×{task.outputHeight}
            </span>
          )}
          {task.elapsedMs != null && (
            <span className="shrink-0" style={{ color: 'var(--text-muted)' }}>
              {task.elapsedMs} ms
            </span>
          )}
          {noteText && (
            <span className="truncate" style={{ color: 'var(--warning)' }} title={noteText}>
              {noteText}
            </span>
          )}
          {task.error && (
            <span className="truncate" style={{ color: 'var(--danger)' }} title={task.error}>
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
            {dict.row.waiting}
          </span>
        )}
        {task.status === 'cancelled' && (
          <span className="text-xs" style={{ color: 'var(--text-muted)' }}>
            {dict.row.cancelled}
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
            {dict.row.optimal}
          </span>
        )}
        {task.status === 'done' && ratio && (
          <span
            className="flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-semibold"
            style={{
              background: ratio.saved
                ? 'var(--success-soft)'
                : 'var(--bg-subtle)',
              color: ratio.saved ? 'var(--success)' : 'var(--text-secondary)',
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
            {dict.row.failed}
          </span>
        )}
      </div>

      {/* Row actions */}
      <div className="flex shrink-0 items-center gap-1">
        {canCompare && (
          <button
            type="button"
            onClick={() => onCompare(task)}
            title={dict.row.compare}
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
            title={dict.row.reveal}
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
            title={dict.row.download}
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
          title={dict.row.recompress}
          className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg transition-colors hover:bg-[var(--bg-hover)] disabled:opacity-40"
          style={{ color: 'var(--text-secondary)' }}
        >
          <RefreshCw className="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          onClick={() => onRemove(task.id)}
          title={dict.row.remove}
          className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg transition-colors hover:bg-[var(--bg-hover)]"
          style={{ color: 'var(--text-secondary)' }}
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>
    </div>
  );
});
