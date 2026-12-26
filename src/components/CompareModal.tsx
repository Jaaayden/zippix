import { useCallback, useEffect, useRef, useState } from 'react';
import { ArrowLeftRight, Minus, Plus, Undo2, X } from 'lucide-react';
import { useI18n } from '../i18n';
import type { ImageTask, PreviewData } from '../types';
import { formatBytes, formatLabel, formatRatio } from '../utils/format';

interface CompareModalProps {
  task: ImageTask | null;
  preview: PreviewData | null;
  loading: boolean;
  isDesktop?: boolean;
  isRunning?: boolean;
  isRestoring?: boolean;
  onRestore?: (task: ImageTask) => void;
  onClose: () => void;
}

const MIN_ZOOM = 0.5;
const MAX_ZOOM = 4;

export function CompareModal({
  task,
  preview,
  loading,
  isDesktop = false,
  isRunning = false,
  isRestoring = false,
  onRestore,
  onClose,
}: CompareModalProps) {
  const { dict } = useI18n();
  const [split, setSplit] = useState(50);
  const [zoom, setZoom] = useState<'fit' | number>('fit');
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const [naturalSize, setNaturalSize] = useState<{ width: number; height: number } | null>(
    null
  );
  const [viewportSize, setViewportSize] = useState({ width: 800, height: 500 });
  const [draggingMode, setDraggingMode] = useState<'split' | 'pan' | null>(null);

  const viewportRef = useRef<HTMLDivElement | null>(null);
  const dragStartRef = useRef<{ x: number; y: number; panX: number; panY: number }>({
    x: 0,
    y: 0,
    panX: 0,
    panY: 0,
  });

  const applyZoom = useCallback((next: 'fit' | number) => {
    if (next === 'fit') {
      setZoom('fit');
      setPan({ x: 0, y: 0 });
    } else {
      setZoom(Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, Number(next.toFixed(2)))));
    }
  }, []);

  const stepZoom = useCallback(
    (delta: number) => {
      setZoom((prev) => {
        const cur = prev === 'fit' ? 1 : prev;
        const next = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, Number((cur + delta).toFixed(2))));
        return next;
      });
    },
    []
  );

  useEffect(() => {
    if (!task) return;
    setSplit(50);
    setZoom('fit');
    setPan({ x: 0, y: 0 });
    setNaturalSize(null);
    setDraggingMode(null);
  }, [task]);

  useEffect(() => {
    if (!task) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        onClose();
      } else if (e.key === '0') {
        applyZoom('fit');
      } else if (e.key === '1') {
        applyZoom(1);
        setPan({ x: 0, y: 0 });
      } else if (e.key === '2') {
        applyZoom(2);
        setPan({ x: 0, y: 0 });
      } else if (e.key === '+' || e.key === '=') {
        stepZoom(0.25);
      } else if (e.key === '-') {
        stepZoom(-0.25);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [task, onClose, applyZoom, stepZoom]);

  useEffect(() => {
    if (!task || !viewportRef.current) return;
    const el = viewportRef.current;
    const update = () => {
      setViewportSize({
        width: el.clientWidth || 800,
        height: el.clientHeight || 500,
      });
    };
    update();
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(update);
    observer.observe(el);
    return () => observer.disconnect();
  }, [task, loading, preview]);

  const updateSplitFromClientX = useCallback((clientX: number) => {
    const el = viewportRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const pct = ((clientX - rect.left) / Math.max(1, rect.width)) * 100;
    setSplit(Math.min(100, Math.max(0, pct)));
  }, []);

  const handlePointerDown = useCallback(
    (e: React.PointerEvent<HTMLDivElement>, forcedMode?: 'split') => {
      if (e.button !== 0 || !preview) return;
      e.stopPropagation();
      const mode: 'split' | 'pan' =
        forcedMode === 'split' || zoom === 'fit' ? 'split' : 'pan';
      setDraggingMode(mode);
      dragStartRef.current = {
        x: e.clientX,
        y: e.clientY,
        panX: pan.x,
        panY: pan.y,
      };
      if (mode === 'split') {
        updateSplitFromClientX(e.clientX);
      }
      viewportRef.current?.setPointerCapture(e.pointerId);
    },
    [preview, zoom, pan.x, pan.y, updateSplitFromClientX]
  );

  const handlePointerMove = useCallback(
    (e: React.PointerEvent<HTMLDivElement>) => {
      if (!draggingMode) return;
      if (draggingMode === 'split') {
        updateSplitFromClientX(e.clientX);
      } else {
        setPan({
          x: dragStartRef.current.panX + (e.clientX - dragStartRef.current.x),
          y: dragStartRef.current.panY + (e.clientY - dragStartRef.current.y),
        });
      }
    },
    [draggingMode, updateSplitFromClientX]
  );

  const handlePointerUp = useCallback((e: React.PointerEvent<HTMLDivElement>) => {
    if (!draggingMode) return;
    setDraggingMode(null);
    if (viewportRef.current?.hasPointerCapture(e.pointerId)) {
      viewportRef.current.releasePointerCapture(e.pointerId);
    }
  }, [draggingMode]);

  const handleWheel = useCallback((e: React.WheelEvent<HTMLDivElement>) => {
    if (!preview) return;
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.15 : 1 / 1.15;
    setZoom((prev) => {
      const current = prev === 'fit' ? 1 : prev;
      const next = current * factor;
      if (e.deltaY > 0 && next < 0.95 && prev === 1) {
        setPan({ x: 0, y: 0 });
        return 'fit';
      }
      if (next < MIN_ZOOM) {
        setPan({ x: 0, y: 0 });
        return 'fit';
      }
      return Math.min(MAX_ZOOM, Number(next.toFixed(2)));
    });
  }, [preview]);

  const handleDoubleClick = useCallback(() => {
    if (zoom === 'fit') {
      setZoom(1);
      setPan({ x: 0, y: 0 });
    } else {
      applyZoom('fit');
    }
  }, [zoom, applyZoom]);

  if (!task) return null;

  const ratio =
    task.outputSize != null ? formatRatio(task.originalSize, task.outputSize) : null;

  const refW = naturalSize?.width || task.originalWidth || viewportSize.width;
  const refH = naturalSize?.height || task.originalHeight || viewportSize.height;
  const isZoomed = zoom !== 'fit';
  const zoomScale = isZoomed ? zoom : 1;
  const scaledW = Math.round(refW * zoomScale);
  const scaledH = Math.round(refH * zoomScale);

  const imageStyle: React.CSSProperties = isZoomed
    ? {
        position: 'absolute',
        left: '50%',
        top: '50%',
        width: `${scaledW}px`,
        height: `${scaledH}px`,
        maxWidth: 'none',
        maxHeight: 'none',
        transform: `translate(calc(-50% + ${pan.x}px), calc(-50% + ${pan.y}px))`,
        imageRendering: zoomScale >= 2 ? 'pixelated' : 'auto',
      }
    : {};

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-5 backdrop-blur-[2px]"
      onClick={onClose}
    >
      <div
        className="flex h-[84vh] w-full max-w-5xl flex-col overflow-hidden rounded-2xl border"
        style={{
          background: 'var(--bg-surface)',
          borderColor: 'var(--border-color)',
          boxShadow: 'var(--shadow-modal)',
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="flex items-center justify-between gap-3 border-b px-5 py-3"
          style={{ borderColor: 'var(--border-color)' }}
        >
          <div className="min-w-0">
            <div className="truncate text-sm font-semibold" style={{ color: 'var(--text-primary)' }}>
              {task.name}
            </div>
            <div
              className="mt-0.5 flex flex-wrap items-center gap-2 text-xs"
              style={{ color: 'var(--text-secondary)' }}
            >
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

          <div className="flex shrink-0 items-center gap-2">
            {/* Zoom toolbar */}
            <div
              className="flex items-center gap-0.5 rounded-lg border p-0.5 text-[11px] font-medium"
              style={{
                background: 'var(--bg-input)',
                borderColor: 'var(--border-color)',
                color: 'var(--text-secondary)',
              }}
            >
              <button
                type="button"
                onClick={() => applyZoom('fit')}
                className="cursor-pointer rounded-md px-2 py-1 transition-colors"
                style={{
                  background: zoom === 'fit' ? 'var(--accent-soft)' : 'transparent',
                  color: zoom === 'fit' ? 'var(--accent)' : undefined,
                }}
              >
                {dict.compare.fit}
              </button>
              <button
                type="button"
                onClick={() => {
                  applyZoom(1);
                  setPan({ x: 0, y: 0 });
                }}
                className="cursor-pointer rounded-md px-2 py-1 transition-colors"
                style={{
                  background: zoom === 1 ? 'var(--accent-soft)' : 'transparent',
                  color: zoom === 1 ? 'var(--accent)' : undefined,
                }}
              >
                100%
              </button>
              <button
                type="button"
                onClick={() => {
                  applyZoom(2);
                  setPan({ x: 0, y: 0 });
                }}
                className="cursor-pointer rounded-md px-2 py-1 transition-colors"
                style={{
                  background: zoom === 2 ? 'var(--accent-soft)' : 'transparent',
                  color: zoom === 2 ? 'var(--accent)' : undefined,
                }}
              >
                200%
              </button>
              <span
                className="mx-0.5 h-4 w-px"
                style={{ background: 'var(--border-color)' }}
                aria-hidden="true"
              />
              <button
                type="button"
                onClick={() => stepZoom(-0.25)}
                title={dict.compare.zoomOut}
                className="flex h-6 w-6 cursor-pointer items-center justify-center rounded-md hover:bg-[var(--bg-hover)]"
              >
                <Minus className="h-3 w-3" />
              </button>
              <span className="min-w-[40px] text-center font-mono text-[10px]">
                {zoom === 'fit' ? dict.compare.fit : `${Math.round(zoom * 100)}%`}
              </span>
              <button
                type="button"
                onClick={() => stepZoom(0.25)}
                title={dict.compare.zoomIn}
                className="flex h-6 w-6 cursor-pointer items-center justify-center rounded-md hover:bg-[var(--bg-hover)]"
              >
                <Plus className="h-3 w-3" />
              </button>
            </div>

            {isDesktop && task.canRestore && onRestore && (
              <button
                type="button"
                disabled={isRunning || isRestoring}
                onClick={() => {
                  onRestore(task);
                  onClose();
                }}
                className="flex cursor-pointer items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)] disabled:cursor-not-allowed disabled:opacity-45"
                style={{
                  borderColor: 'var(--warning)',
                  background: 'var(--warning-soft)',
                  color: 'var(--warning)',
                }}
              >
                <Undo2 className="h-3.5 w-3.5 shrink-0" />
                {dict.compare.restoreOriginal}
              </button>
            )}

            <button
              type="button"
              onClick={onClose}
              className="flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg hover:bg-[var(--bg-hover)]"
              style={{ color: 'var(--text-secondary)' }}
              aria-label={dict.app.close}
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>

        <div className="relative flex flex-1 items-center justify-center overflow-hidden p-4 checkerboard">
          {loading || !preview ? (
            <div className="text-sm" style={{ color: 'var(--text-secondary)' }}>
              {dict.compare.loading}
            </div>
          ) : (
            <div
              ref={viewportRef}
              onPointerDown={(e) => handlePointerDown(e)}
              onPointerMove={handlePointerMove}
              onPointerUp={handlePointerUp}
              onPointerCancel={handlePointerUp}
              onWheel={handleWheel}
              onDoubleClick={handleDoubleClick}
              className="relative h-full w-full touch-none select-none overflow-hidden rounded-xl"
              style={{
                cursor:
                  draggingMode === 'split'
                    ? 'ew-resize'
                    : draggingMode === 'pan'
                      ? 'grabbing'
                      : isZoomed
                        ? 'grab'
                        : 'ew-resize',
              }}
            >
              {/* Compressed image (right / base) */}
              <img
                src={preview.compressedUrl}
                alt={dict.compare.compressed}
                draggable={false}
                className={isZoomed ? undefined : 'absolute inset-0 h-full w-full object-contain'}
                style={imageStyle}
              />
              {/* Original image (left / clipped) */}
              <div
                className="pointer-events-none absolute inset-0 overflow-hidden"
                style={{ clipPath: `inset(0 ${100 - split}% 0 0)` }}
              >
                <img
                  src={preview.originalUrl}
                  alt={dict.compare.original}
                  draggable={false}
                  onLoad={(e) => {
                    const img = e.currentTarget;
                    if (img.naturalWidth > 0 && img.naturalHeight > 0) {
                      setNaturalSize({ width: img.naturalWidth, height: img.naturalHeight });
                    }
                  }}
                  className={isZoomed ? undefined : 'h-full w-full object-contain'}
                  style={imageStyle}
                />
              </div>

              {/* Badges */}
              <div className="pointer-events-none absolute top-3 left-3 rounded-md bg-black/60 px-2 py-1 text-xs font-medium text-white">
                {dict.compare.original} · {formatBytes(task.originalSize)}
              </div>
              <div className="pointer-events-none absolute top-3 right-3 rounded-md bg-black/60 px-2 py-1 text-xs font-medium text-white">
                {dict.compare.compressed} ·{' '}
                {task.outputSize != null ? formatBytes(task.outputSize) : '-'}
              </div>
              {isZoomed && (
                <div className="pointer-events-none absolute bottom-3 left-1/2 -translate-x-1/2 rounded-full bg-black/60 px-2.5 py-1 text-[11px] text-white/90">
                  {dict.compare.panHint}
                </div>
              )}

              {/* Interactive divider hit strip & visible handle */}
              <div
                onPointerDown={(e) => handlePointerDown(e, 'split')}
                className="absolute inset-y-0 z-10 w-7 -translate-x-1/2 cursor-ew-resize"
                style={{ left: `${split}%` }}
                aria-label={dict.compare.sliderLabel}
                role="slider"
                aria-valuemin={0}
                aria-valuemax={100}
                aria-valuenow={Math.round(split)}
              >
                <div className="pointer-events-none absolute inset-y-0 left-1/2 w-0.5 -translate-x-1/2 bg-white shadow-[0_0_8px_rgba(0,0,0,0.5)]" />
                <div className="pointer-events-none absolute top-1/2 left-1/2 flex h-9 w-9 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border border-white/70 bg-black/65 text-white shadow-lg">
                  <ArrowLeftRight className="h-4 w-4" />
                </div>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
