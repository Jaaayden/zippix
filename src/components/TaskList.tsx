import { useEffect, useMemo, useRef, useState } from 'react';
import {
  AlertCircle,
  AlertTriangle,
  CheckSquare,
  Image as ImageIcon,
  ImagePlus,
  Loader2,
  RefreshCw,
  RotateCcw,
  Trash2,
  Undo2,
} from 'lucide-react';
import { useI18n } from '../i18n';
import type { ImageTask, TaskFilter } from '../types';
import { formatBytes, formatRatio } from '../utils/format';
import { isMacPlatform } from '../utils/platform';
import { TASK_ROW_HEIGHT, TaskRow } from './TaskRow';

const ROW_GAP = 6;
const ROW_STRIDE = TASK_ROW_HEIGHT + ROW_GAP;
const OVERSCAN = 14;

interface TaskCounts {
  total: number;
  done: number;
  skipped: number;
  attention: number;
  error: number;
  completed: number;
  totalIn: number;
  totalOut: number;
  savedBytes: number;
}

interface TaskListProps {
  tasks: ImageTask[];
  filteredTasks: ImageTask[];
  filter: TaskFilter;
  onFilterChange: (next: TaskFilter) => void;
  counts: TaskCounts;
  isDesktop: boolean;
  isDragging: boolean;
  isScanning: boolean;
  isRunning: boolean;
  isRestoring: boolean;
  modalOpen?: boolean;
  selectionMode: boolean;
  selectedIds: Set<string>;
  onToggleSelectionMode: () => void;
  onExitSelectionMode: () => void;
  onToggleSelectTask: (id: string, shiftKey: boolean) => void;
  onToggleSelectAllFiltered: () => void;
  onSelectAllFiltered: () => void;
  onClearSelection: () => void;
  onRestoreSelected: () => void;
  onRecompressSelected: () => void;
  onRemoveSelected: () => void;
  onEmptyClick: () => void;
  onCompare: (task: ImageTask) => void;
  onReveal: (path: string) => void;
  onDownload: (task: ImageTask) => void;
  onRecompress: (task: ImageTask) => void;
  onRestore: (task: ImageTask) => void;
  onRetryFailed: () => void;
  onRemove: (id: string) => void;
}

export function TaskList({
  tasks,
  filteredTasks,
  filter,
  onFilterChange,
  counts,
  isDesktop,
  isDragging,
  isScanning,
  isRunning,
  isRestoring,
  modalOpen = false,
  selectionMode,
  selectedIds,
  onToggleSelectionMode,
  onExitSelectionMode,
  onToggleSelectTask,
  onToggleSelectAllFiltered,
  onSelectAllFiltered,
  onClearSelection,
  onRestoreSelected,
  onRecompressSelected,
  onRemoveSelected,
  onEmptyClick,
  onCompare,
  onReveal,
  onDownload,
  onRecompress,
  onRestore,
  onRetryFailed,
  onRemove,
}: TaskListProps) {
  const { dict } = useI18n();
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const selectAllRef = useRef<HTMLInputElement | null>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewportHeight, setViewportHeight] = useState(380);

  const inViewSelectedCount = useMemo(
    () => filteredTasks.reduce((acc, t) => acc + (selectedIds.has(t.id) ? 1 : 0), 0),
    [filteredTasks, selectedIds]
  );
  const allInViewSelected =
    filteredTasks.length > 0 && inViewSelectedCount === filteredTasks.length;
  const someInViewSelected =
    inViewSelectedCount > 0 && inViewSelectedCount < filteredTasks.length;

  const restorableSelectedCount = useMemo(() => {
    if (!isDesktop || selectedIds.size === 0) return 0;
    return tasks.reduce(
      (acc, t) => acc + (selectedIds.has(t.id) && t.canRestore && t.sourcePath ? 1 : 0),
      0
    );
  }, [isDesktop, tasks, selectedIds]);

  useEffect(() => {
    if (selectAllRef.current) {
      selectAllRef.current.indeterminate = someInViewSelected;
    }
  }, [someInViewSelected, selectionMode]);

  useEffect(() => {
    if (!selectionMode || modalOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable)
      ) {
        return;
      }
      if (e.key === 'Escape') {
        onExitSelectionMode();
      } else if ((e.metaKey || e.ctrlKey) && !e.altKey && e.key.toLowerCase() === 'a') {
        e.preventDefault();
        onSelectAllFiltered();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [selectionMode, modalOpen, onExitSelectionMode, onSelectAllFiltered]);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const update = () => setViewportHeight(el.clientHeight || 380);
    update();
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(update);
    observer.observe(el);
    return () => observer.disconnect();
  }, [tasks.length > 0]);

  // Reset scroll offset when switching filter tabs
  useEffect(() => {
    if (scrollRef.current) {
      scrollRef.current.scrollTop = 0;
    }
    setScrollTop(0);
  }, [filter]);

  const totalHeight = Math.max(0, filteredTasks.length * ROW_STRIDE - ROW_GAP);

  const { startIndex, visibleSlice } = useMemo(() => {
    const start = Math.max(0, Math.floor(scrollTop / ROW_STRIDE) - OVERSCAN);
    const visibleCount = Math.ceil(viewportHeight / ROW_STRIDE) + OVERSCAN * 2;
    const end = Math.min(filteredTasks.length, start + visibleCount);
    return {
      startIndex: start,
      visibleSlice: filteredTasks.slice(start, end),
    };
  }, [filteredTasks, scrollTop, viewportHeight]);

  const filterItems: Array<{
    key: TaskFilter;
    label: string;
    count: number;
    title?: string;
    warning?: boolean;
    danger?: boolean;
  }> = [
    { key: 'all', label: dict.filters.all, count: counts.total },
    { key: 'done', label: dict.filters.done, count: counts.done },
    { key: 'skipped', label: dict.filters.skipped, count: counts.skipped },
    {
      key: 'attention',
      label: dict.filters.attention,
      count: counts.attention,
      title: dict.filters.attentionTitle,
      warning: true,
    },
    { key: 'error', label: dict.filters.error, count: counts.error, danger: true },
  ];

  const isEmpty = tasks.length === 0;

  return (
    <main
      className="relative flex-1 overflow-hidden"
      style={{
        background: isDragging ? 'var(--bg-dropzone-hover)' : 'var(--bg-dropzone)',
      }}
    >
      {/* Drag overlay */}
      {isDragging && (
        <div
          className="pointer-events-none absolute inset-3 z-20 flex flex-col items-center justify-center rounded-2xl border-2 border-dashed"
          style={{
            borderColor: 'var(--accent)',
            background: 'var(--accent-soft)',
          }}
        >
          <ImagePlus className="mb-2 h-10 w-10" style={{ color: 'var(--accent)' }} />
          <div className="text-sm font-medium" style={{ color: 'var(--accent)' }}>
            {dict.dropzone.releaseToStart}
          </div>
        </div>
      )}

      {isScanning && (
        <div
          className="pointer-events-none absolute top-3 left-1/2 z-20 flex -translate-x-1/2 items-center gap-2 rounded-full border px-3.5 py-1.5 text-xs font-medium shadow-md"
          style={{
            background: 'var(--bg-surface)',
            borderColor: 'var(--border-color)',
            color: 'var(--text-primary)',
          }}
        >
          <Loader2
            className="h-3.5 w-3.5 animate-spin"
            style={{ color: 'var(--accent)' }}
          />
          {dict.dropzone.scanning}
        </div>
      )}

      <div className="flex h-full flex-col">
        {/* Always-visible status & attention filter bar */}
        <div
          className="flex shrink-0 items-center justify-between gap-2 border-b px-3 py-1.5 text-xs"
          style={{
            background: 'var(--bg-surface)',
            borderColor: 'var(--border-color)',
          }}
        >
          <div className="flex items-center gap-1.5 overflow-x-auto">
            {selectionMode && !isEmpty && (
              <label
                className="mr-1 flex shrink-0 cursor-pointer items-center gap-1.5 pr-1 text-[11px] font-medium"
                style={{ color: 'var(--text-primary)' }}
                title={dict.filters.selectAllInView}
              >
                <input
                  ref={selectAllRef}
                  type="checkbox"
                  checked={allInViewSelected}
                  disabled={filteredTasks.length === 0}
                  onChange={onToggleSelectAllFiltered}
                  className="h-3.5 w-3.5 cursor-pointer accent-[var(--accent)] disabled:cursor-not-allowed"
                />
              </label>
            )}
            {filterItems.map((item) => {
              const active = filter === item.key && !isEmpty;
              const highlightDanger = Boolean(item.danger && item.count > 0);
              const highlightWarning = Boolean(item.warning && item.count > 0);
              const isZeroMuted = !active && item.count === 0 && !isEmpty;

              const bg = highlightDanger
                ? active
                  ? 'var(--danger)'
                  : 'var(--danger-soft)'
                : highlightWarning
                  ? active
                    ? 'var(--warning)'
                    : 'var(--warning-soft)'
                  : active
                    ? 'var(--accent-soft)'
                    : 'transparent';
              const border = highlightDanger
                ? 'var(--danger)'
                : highlightWarning
                  ? 'var(--warning)'
                  : active
                    ? 'var(--accent)'
                    : 'var(--border-color)';
              const color = highlightDanger
                ? active
                  ? '#ffffff'
                  : 'var(--danger)'
                : highlightWarning
                  ? active
                    ? '#ffffff'
                    : 'var(--warning)'
                  : active
                    ? 'var(--accent)'
                    : 'var(--text-secondary)';

              return (
                <button
                  key={item.key}
                  type="button"
                  disabled={isEmpty}
                  title={item.title}
                  onClick={() => onFilterChange(item.key)}
                  className={`flex shrink-0 items-center gap-1 rounded-full border px-2.5 py-0.5 text-[11px] font-medium transition-colors ${
                    isEmpty
                      ? 'cursor-default opacity-55'
                      : isZeroMuted
                        ? 'cursor-pointer opacity-65 hover:opacity-100'
                        : 'cursor-pointer'
                  }`}
                  style={{
                    background: bg,
                    borderColor: border,
                    color,
                  }}
                >
                  {highlightDanger && <AlertCircle className="h-3 w-3 shrink-0" />}
                  {highlightWarning && <AlertTriangle className="h-3 w-3 shrink-0" />}
                  <span>{item.label}</span>
                  <span className="font-mono text-[10px] opacity-90">{item.count}</span>
                </button>
              );
            })}
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            {counts.error > 0 && !isRunning && !isRestoring && (
              <button
                type="button"
                onClick={onRetryFailed}
                className="flex shrink-0 cursor-pointer items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] font-medium text-white transition-opacity hover:opacity-90"
                style={{ background: 'var(--danger)' }}
              >
                <RotateCcw className="h-3 w-3" />
                {dict.filters.retryFailed(counts.error)}
              </button>
            )}
            {!isEmpty && (
              <button
                type="button"
                onClick={onToggleSelectionMode}
                className="flex shrink-0 cursor-pointer items-center gap-1 rounded-full border px-2.5 py-0.5 text-[11px] font-medium transition-colors hover:bg-[var(--bg-hover)]"
                style={{
                  background: selectionMode ? 'var(--accent-soft)' : 'transparent',
                  borderColor: selectionMode ? 'var(--accent)' : 'var(--border-color)',
                  color: selectionMode ? 'var(--accent)' : 'var(--text-secondary)',
                }}
              >
                <CheckSquare className="h-3 w-3 shrink-0" />
                {selectionMode ? dict.filters.doneSelecting : dict.filters.select}
              </button>
            )}
          </div>
        </div>

        {/* Batch selection toolbar */}
        {selectionMode && !isEmpty && (
          <div
            className="flex shrink-0 items-center justify-between gap-2 border-b px-3 py-1.5 text-xs"
            style={{
              background: 'var(--accent-soft)',
              borderColor: 'var(--border-color)',
              color: 'var(--text-primary)',
            }}
          >
            <div className="flex items-center gap-2 text-[11px] font-medium">
              <span style={{ color: 'var(--accent)' }}>
                {dict.filters.selectedCount(selectedIds.size, inViewSelectedCount)}
              </span>
              {selectedIds.size > 0 && (
                <button
                  type="button"
                  onClick={onClearSelection}
                  className="cursor-pointer underline-offset-2 hover:underline"
                  style={{ color: 'var(--text-secondary)' }}
                >
                  {dict.filters.clearSelection}
                </button>
              )}
            </div>

            <div className="flex shrink-0 items-center gap-1.5">
              {isDesktop && restorableSelectedCount > 0 && (
                <button
                  type="button"
                  disabled={isRunning || isRestoring}
                  onClick={onRestoreSelected}
                  className="flex cursor-pointer items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] font-medium text-white transition-opacity hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-45"
                  style={{ background: 'var(--warning)' }}
                >
                  {isRestoring ? (
                    <Loader2 className="h-3 w-3 shrink-0 animate-spin" />
                  ) : (
                    <Undo2 className="h-3 w-3 shrink-0" />
                  )}
                  {dict.filters.restoreSelected(restorableSelectedCount)}
                </button>
              )}
              <button
                type="button"
                disabled={isRunning || isRestoring || selectedIds.size === 0}
                onClick={onRecompressSelected}
                className="flex cursor-pointer items-center gap-1 rounded-full border px-2.5 py-0.5 text-[11px] font-medium transition-colors hover:bg-[var(--bg-hover)] disabled:cursor-not-allowed disabled:opacity-45"
                style={{
                  background: 'var(--bg-surface)',
                  borderColor: 'var(--border-color)',
                  color: 'var(--text-primary)',
                }}
              >
                <RefreshCw className="h-3 w-3 shrink-0" />
                {dict.filters.recompressSelected(selectedIds.size)}
              </button>
              <button
                type="button"
                disabled={isRestoring || selectedIds.size === 0}
                onClick={onRemoveSelected}
                className="flex cursor-pointer items-center gap-1 rounded-full border px-2.5 py-0.5 text-[11px] font-medium transition-colors hover:bg-[var(--bg-hover)] disabled:cursor-not-allowed disabled:opacity-45"
                style={{
                  background: 'var(--bg-surface)',
                  borderColor: 'var(--border-color)',
                  color: 'var(--danger)',
                }}
              >
                <Trash2 className="h-3 w-3 shrink-0" />
                {dict.filters.removeSelected(selectedIds.size)}
              </button>
            </div>
          </div>
        )}

        {isEmpty ? (
          <div
            className="flex flex-1 cursor-pointer flex-col items-center justify-center gap-2 px-6 text-center"
            onClick={onEmptyClick}
          >
            <ImageIcon
              className="mb-1 h-12 w-12 opacity-65"
              strokeWidth={1.5}
              style={{ color: 'var(--text-secondary)' }}
            />
            <div className="text-base font-medium" style={{ color: 'var(--text-primary)' }}>
              {dict.dropzone.title}
            </div>
            <div className="text-xs" style={{ color: 'var(--text-muted)' }}>
              {isDesktop
                ? isMacPlatform
                  ? dict.dropzone.subtitleDesktopMac
                  : dict.dropzone.subtitleDesktop
                : dict.dropzone.subtitleWeb}
            </div>
          </div>
        ) : (
          <>
            {/* Virtualized scroll list */}
            <div
              ref={scrollRef}
              onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}
              className="flex-1 overflow-y-auto px-3 py-2"
            >
              {filteredTasks.length === 0 ? (
                <div
                  className="flex h-full items-center justify-center text-xs"
                  style={{ color: 'var(--text-muted)' }}
                >
                  {dict.filters.emptyFiltered}
                </div>
              ) : (
                <div
                  className="relative w-full"
                  style={{ height: `${totalHeight}px` }}
                >
                  {visibleSlice.map((task, idx) => {
                    const absoluteIndex = startIndex + idx;
                    return (
                      <div
                        key={task.id}
                        className="absolute right-0 left-0"
                        style={{
                          transform: `translateY(${absoluteIndex * ROW_STRIDE}px)`,
                        }}
                      >
                        <TaskRow
                          task={task}
                          isDesktop={isDesktop}
                          isRunning={isRunning}
                          isRestoring={isRestoring}
                          selectionMode={selectionMode}
                          selected={selectedIds.has(task.id)}
                          onToggleSelect={onToggleSelectTask}
                          onCompare={onCompare}
                          onReveal={onReveal}
                          onDownload={onDownload}
                          onRecompress={onRecompress}
                          onRestore={onRestore}
                          onRemove={onRemove}
                        />
                      </div>
                    );
                  })}
                </div>
              )}
            </div>

            {/* Summary strip */}
            {(counts.completed > 0 || counts.error > 0 || counts.attention > 0) && (
              <div
                className="flex shrink-0 items-center justify-between gap-2 border-t px-4 py-1.5 text-xs"
                style={{
                  background: 'var(--bg-surface)',
                  borderColor: 'var(--border-color)',
                  color: 'var(--text-secondary)',
                }}
              >
                <div className="flex items-center gap-2">
                  <span>{dict.summary.completed(counts.completed, counts.total)}</span>
                  {counts.error > 0 && (
                    <button
                      type="button"
                      onClick={() => onFilterChange(filter === 'error' ? 'all' : 'error')}
                      className="flex shrink-0 cursor-pointer items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-medium transition-opacity hover:opacity-90"
                      style={{
                        background:
                          filter === 'error' ? 'var(--danger)' : 'var(--danger-soft)',
                        borderColor: 'var(--danger)',
                        color: filter === 'error' ? '#ffffff' : 'var(--danger)',
                      }}
                    >
                      <AlertCircle className="h-3 w-3 shrink-0" />
                      <span>
                        {filter === 'error'
                          ? dict.filters.showAll
                          : dict.filters.showFailed(counts.error)}
                      </span>
                    </button>
                  )}
                  {counts.attention > counts.error && (
                    <button
                      type="button"
                      onClick={() =>
                        onFilterChange(filter === 'attention' ? 'all' : 'attention')
                      }
                      title={dict.filters.attentionTitle}
                      className="flex shrink-0 cursor-pointer items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-medium transition-opacity hover:opacity-90"
                      style={{
                        background:
                          filter === 'attention' ? 'var(--warning)' : 'var(--warning-soft)',
                        borderColor: 'var(--warning)',
                        color: filter === 'attention' ? '#ffffff' : 'var(--warning)',
                      }}
                    >
                      <AlertTriangle className="h-3 w-3 shrink-0" />
                      <span>
                        {filter === 'attention'
                          ? dict.filters.showAll
                          : dict.filters.showAttention(counts.attention)}
                      </span>
                    </button>
                  )}
                </div>
                {counts.completed > 0 && (
                  <span className="flex items-center gap-2">
                    <span>
                      {formatBytes(counts.totalIn)} → {formatBytes(counts.totalOut)}
                    </span>
                    {counts.savedBytes > 0 && (
                      <span
                        className="font-semibold"
                        style={{ color: 'var(--success)' }}
                      >
                        {dict.summary.saved(
                          formatBytes(counts.savedBytes),
                          formatRatio(counts.totalIn, counts.totalOut).label
                        )}
                      </span>
                    )}
                  </span>
                )}
              </div>
            )}
          </>
        )}
      </div>
    </main>
  );
}
