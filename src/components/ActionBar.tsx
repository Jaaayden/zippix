import { Archive, CheckCheck, FolderPlus, ImagePlus, RefreshCw, Square, Trash2 } from 'lucide-react';
import { useI18n } from '../i18n';
import { isMacPlatform } from '../utils/platform';

interface ActionBarProps {
  isDesktop: boolean;
  isRunning: boolean;
  isRestoring?: boolean;
  taskCount: number;
  completedCount: number;
  settingsChanged?: boolean;
  onAddFiles: () => void;
  onAddFolder: () => void;
  onDownloadZip: () => void;
  onClearCompleted: () => void;
  onClearList: () => void;
  onStop: () => void;
  onRecompressAll: () => void;
}

export function ActionBar({
  isDesktop,
  isRunning,
  isRestoring = false,
  taskCount,
  completedCount,
  settingsChanged = false,
  onAddFiles,
  onAddFolder,
  onDownloadZip,
  onClearCompleted,
  onClearList,
  onStop,
  onRecompressAll,
}: ActionBarProps) {
  const { dict } = useI18n();
  const addImagesTitle = `${dict.actions.addImages} (${isMacPlatform ? '⌘O' : 'Ctrl+O'})`;
  const addFolderTitle = `${dict.actions.addFolder} (${isMacPlatform ? '⇧⌘O' : 'Ctrl+Shift+O'})`;

  return (
    <div
      className="flex shrink-0 items-center justify-between gap-2 border-t px-4 py-2.5"
      style={{
        background: 'var(--bg-control)',
        borderColor: 'var(--border-color)',
      }}
    >
      <div className="flex items-center gap-2">
        <button
          type="button"
          onClick={onAddFiles}
          disabled={isRestoring}
          title={addImagesTitle}
          className="flex shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-full px-4 py-1.5 text-sm font-medium text-white shadow-sm transition-colors disabled:cursor-not-allowed disabled:opacity-45"
          style={{ background: 'var(--accent)' }}
          onMouseEnter={(e) => {
            if (!isRestoring) e.currentTarget.style.background = 'var(--accent-hover)';
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.background = 'var(--accent)';
          }}
        >
          <ImagePlus className="h-4 w-4 shrink-0" />
          {dict.actions.addImages}
        </button>

        {isDesktop && (
          <button
            type="button"
            onClick={onAddFolder}
            disabled={isRestoring}
            title={addFolderTitle}
            className="flex shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-full border px-3.5 py-1.5 text-sm font-medium transition-colors hover:bg-[var(--bg-hover)] disabled:cursor-not-allowed disabled:opacity-45"
            style={{
              borderColor: 'var(--border-color)',
              color: 'var(--text-primary)',
            }}
          >
            <FolderPlus className="h-4 w-4 shrink-0" />
            {dict.actions.addFolder}
          </button>
        )}

        {!isDesktop && completedCount > 0 && (
          <button
            type="button"
            onClick={onDownloadZip}
            className="flex shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-full border px-3.5 py-1.5 text-sm font-medium transition-colors hover:bg-[var(--bg-hover)]"
            style={{
              borderColor: 'var(--border-color)',
              color: 'var(--text-primary)',
            }}
          >
            <Archive className="h-4 w-4 shrink-0" />
            {dict.actions.downloadZip}
          </button>
        )}
      </div>

      <div className="flex items-center gap-2">
        <button
          type="button"
          onClick={onClearCompleted}
          disabled={completedCount === 0 || isRestoring}
          title={dict.actions.clearCompletedTitle}
          className="flex shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-full border px-3 py-1.5 text-sm font-medium transition-colors hover:bg-[var(--bg-hover)] disabled:cursor-not-allowed disabled:opacity-45"
          style={{
            borderColor: 'var(--border-color)',
            color: 'var(--text-secondary)',
          }}
        >
          <CheckCheck className="h-3.5 w-3.5 shrink-0" />
          {dict.actions.clearCompleted}
        </button>

        <button
          type="button"
          onClick={onClearList}
          disabled={taskCount === 0 || isRestoring}
          className="flex shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-full border px-3.5 py-1.5 text-sm font-medium transition-colors hover:bg-[var(--bg-hover)] disabled:cursor-not-allowed disabled:opacity-45"
          style={{
            borderColor: 'var(--border-color)',
            color: 'var(--text-secondary)',
          }}
        >
          <Trash2 className="h-3.5 w-3.5 shrink-0" />
          {dict.actions.clearList}
        </button>

        {isRunning ? (
          <button
            type="button"
            onClick={onStop}
            className="flex shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-full border px-3.5 py-1.5 text-sm font-medium transition-colors"
            style={{
              borderColor: 'var(--danger)',
              background: 'var(--danger-soft)',
              color: 'var(--danger)',
            }}
          >
            <Square className="h-3.5 w-3.5 shrink-0 fill-current" />
            {dict.actions.stop}
          </button>
        ) : (
          <button
            type="button"
            onClick={onRecompressAll}
            disabled={taskCount === 0 || isRestoring}
            title={
              settingsChanged && taskCount > 0
                ? dict.actions.recompressChangedTitle
                : dict.actions.recompress
            }
            className="relative flex shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-full border px-3.5 py-1.5 text-sm font-medium transition-colors hover:bg-[var(--bg-hover)] disabled:cursor-not-allowed disabled:opacity-45"
            style={{
              borderColor:
                settingsChanged && taskCount > 0
                  ? 'var(--accent)'
                  : 'var(--border-color)',
              background:
                settingsChanged && taskCount > 0 ? 'var(--accent-soft)' : undefined,
              color:
                settingsChanged && taskCount > 0
                  ? 'var(--accent)'
                  : 'var(--text-primary)',
            }}
          >
            <RefreshCw className="h-3.5 w-3.5 shrink-0" />
            {dict.actions.recompress}
            {settingsChanged && taskCount > 0 && (
              <span
                className="h-2 w-2 rounded-full"
                style={{ background: 'var(--accent)' }}
                aria-hidden="true"
              />
            )}
          </button>
        )}
      </div>
    </div>
  );
}
