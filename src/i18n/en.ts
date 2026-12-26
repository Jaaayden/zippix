export const en = {
  app: {
    title: 'Zippix',
    taglineBadge: '',
    downloadDesktop: 'Download Desktop',
    settings: 'Settings',
    close: 'Close',
    dialogImagesFilter: 'Images',
  },
  header: {
    updateReady: (v: string) => `Restart to update v${v}`,
    updateDownloading: (percent: number | null) =>
      percent != null ? `Downloading ${percent}%` : 'Downloading…',
    updateAvailable: (v: string) => `Update v${v}`,
  },
  dropzone: {
    releaseToStart: 'Drop images to start compressing',
    scanning: 'Scanning folder for images…',
    title: 'Drop images here to compress',
    subtitleDesktop:
      'JPG / PNG / GIF / SVG / WebP / AVIF / HEIC · Drag files or folders here',
    subtitleDesktopMac:
      'JPG / PNG / GIF / SVG / WebP / AVIF / HEIC · Drag files, folders, or onto the Dock icon',
    subtitleWeb:
      'JPG / PNG / GIF / SVG / WebP / AVIF / HEIC · 100% local in browser · Drag files or folders',
  },
  filters: {
    all: 'All',
    done: 'Done',
    skipped: 'Optimal',
    attention: 'Attention',
    attentionTitle: 'Failed, cancelled, or items with conversion notices',
    error: 'Failed',
    retryFailed: (count: number) => `Retry failed (${count})`,
    showAttention: (count: number) => `${count} attention · Show`,
    showFailed: (count: number) => `${count} failed · Show`,
    showAll: 'Show all',
    emptyFiltered: 'No items match the current filter.',
    select: 'Select',
    doneSelecting: 'Done',
    selectAllInView: 'Select all in view',
    selectedCount: (total: number, inView: number) =>
      inView !== total ? `${total} selected (${inView} in view)` : `${total} selected`,
    restoreSelected: (count: number) => `Restore (${count})`,
    recompressSelected: (count: number) => `Recompress (${count})`,
    removeSelected: (count: number) => `Remove (${count})`,
    clearSelection: 'Clear selection',
  },
  summary: {
    completed: (done: number, total: number) => `${done} / ${total} completed`,
    saved: (bytes: string, ratio: string) => `Saved ${bytes} (${ratio})`,
  },
  actions: {
    addImages: 'Add Images',
    addFolder: 'Add Folder',
    downloadZip: 'Download ZIP',
    clearCompleted: 'Clear Done',
    clearCompletedTitle:
      'Remove completed and optimal items, keeping failed and pending ones',
    clearList: 'Clear',
    stop: 'Stop',
    recompress: 'Recompress',
    recompressChangedTitle: 'Settings changed — click to recompress with new options',
  },
  row: {
    waiting: 'Waiting',
    cancelled: 'Cancelled',
    optimal: 'Optimal',
    failed: 'Failed',
    restored: 'Restored',
    compare: 'Compare before & after',
    reveal: 'Show in folder',
    download: 'Download',
    recompress: 'Recompress',
    restore: 'Restore original',
    remove: 'Remove',
  },
  controls: {
    width: 'Width',
    height: 'Height',
    auto: 'Auto',
    keepAspect: 'Keep ratio',
    stretch: 'Stretch',
    crop: 'Crop',
    strength: 'Strength',
    targetSize: 'Target size',
    strengthHintLossless: 'Convert / lossless',
    strengthHintVisual: 'Visually lossless',
    strengthHintBalanced: 'Balanced',
    strengthHintHigh: 'High compression',
    maxSizePrefix: 'Max',
    targetSizeHint: '(binary-search best quality)',
    targetFormat: 'Format',
    originalFormat: 'Original',
    outputPath: 'Save to',
    outputMode: 'Output',
    originalDir: 'Same folder',
    overwrite: 'Overwrite',
    customDir: 'Custom folder',
    chooseDir: 'Choose folder…',
    clickToChooseDir: 'Click to choose output folder',
    suffix: 'Suffix',
    suffixExample: (name: string) => `Example: ${name}`,
    overwriteWarn: 'Atomic replace (in-session restore; old format goes to Trash)',
    overwriteWarnTitle:
      'Atomically replaces originals, keeps in-session backups for Restore & Recompress, and moves replaced originals to Trash / Recycle Bin when format changes',
    heicDisabledDesktop:
      'HEIC encoding is not bundled on this platform (native on macOS)',
    heicDisabledWeb:
      'HEIC encoding is unavailable in browsers. Use desktop app or WebP / AVIF',
    webDownload: 'Download / ZIP',
    webDirectory: 'Save to folder',
    webDirectoryTitle: 'Write compressed files directly into a local folder',
    webDirectoryUnsupported: 'This browser does not support folder writing',
    webOverwriteDisabled: 'Overwrite (desktop)',
    webOverwriteDisabledTitle:
      'Overwriting originals is only available in the desktop app',
  },
  settings: {
    title: 'Settings',
    language: 'Language',
    languageDesc: 'Choose interface display language.',
    theme: 'Appearance',
    themeDesc: 'Use light, dark, or match your system preference.',
    themeLight: 'Light',
    themeDark: 'Dark',
    themeSystem: 'System',
    threads: 'Worker threads',
    threadsAuto: (rec: number) => `Auto (${rec} cores)`,
    threadsCount: (n: number) => `${n} threads`,
    threadsAutoLabel: 'Auto',
    preserveExif: 'Preserve EXIF metadata',
    preserveExifDesc:
      'Embeds original camera & GPS EXIF data with Orientation normalized to 1 (off by default for smaller files)',
    preserveIcc: 'Preserve ICC color profile',
    preserveIccDesc:
      'Keeps wide-gamut profiles (e.g., Display P3) to prevent color shifts (JPG / PNG / WebP / HEIC)',
    updates: 'Software Updates',
    currentVersion: 'Current version',
    upToDate: 'You are up to date',
    checkFailed: (err: string) => `Check failed: ${err}`,
    checking: 'Checking…',
    checkNow: 'Check for Updates',
    readyBanner: (v: string) => `v${v} downloaded and ready`,
    downloadingBanner: (v: string, percent: number | null) =>
      percent != null ? `Downloading v${v} (${percent}%)` : `Downloading v${v}…`,
    availableBanner: (v: string) => `New version v${v} available`,
    restartToUpdate: 'Restart & Update',
    viewUpdate: 'View Update',
    autoCheck: 'Automatically check for updates on launch',
    autoDownload: 'Silently download updates in background',
    skippedVersion: (v: string) => `Skipped version v${v}`,
    unskip: 'Unskip',
    webVersionLabel: (v: string) => `v${v} (Web PWA auto-updates)`,
    desktopBuilds: 'Desktop builds',
    footer: (v: string) => `Zippix v${v} · GPL-3.0`,
  },
  updateModal: {
    readyTitle: 'Update Ready',
    errorTitle: 'Update Failed',
    installingTitle: 'Installing Update…',
    availableTitle: 'Update Available',
    releaseNotes: 'Release Notes',
    defaultNotes: 'Performance improvements and bug fixes.',
    statusInstalling: 'Installing and preparing to restart…',
    statusReady: 'Download complete. Restart to apply the update.',
    statusDownloading: 'Downloading update package…',
    downloadingShort: 'Downloading',
    downloadedProgress: (dl: string) => `Downloaded ${dl}`,
    runningWarning:
      'A compression batch is running. Restarting now will interrupt unfinished tasks.',
    manualDownload: 'Download manually from GitHub Releases',
    skipVersion: 'Skip this version',
    close: 'Close',
    later: 'Later',
    restarting: 'Restarting…',
    downloading: 'Downloading…',
    restartNow: 'Restart & Update',
    retry: 'Retry Update',
    updateNow: 'Update & Restart',
  },
  compare: {
    loading: 'Generating preview…',
    original: 'Original',
    compressed: 'Compressed',
    sliderLabel: 'Before and after comparison slider',
    fit: 'Fit',
    zoomIn: 'Zoom in',
    zoomOut: 'Zoom out',
    panHint: 'Drag to pan · Drag divider to compare',
    restoreOriginal: 'Restore original',
  },
  animatedModal: {
    title: (count: number) =>
      count === 1
        ? 'Animated image detected'
        : `${count} animated images detected`,
    description:
      'Your current output settings will discard animation and keep only the first frame for the following files:',
    overwriteWarning:
      'Overwrite mode is enabled — originals will be replaced (in-session restore stays available, and replaced files with a changed extension go to Trash / Recycle Bin).',
    moreFiles: (count: number) => `+${count} more animated file(s)`,
    keepFormat: 'Keep animated format (Recommended)',
    keepFormatDesc:
      'Keep these files in their original format (GIF stays animated; other animated formats stay untouched).',
    skipAnimated: 'Skip animated images',
    skipAnimatedDesc:
      'Leave animated images untouched and process only static images.',
    convertFirstFrame: 'Convert first frame anyway',
    convertFirstFrameDesc:
      'Convert/resize using only the first frame (remaining frames will be dropped).',
    cancel: 'Cancel',
  },
  riskConfirmModal: {
    titleClose: 'Unresolved attention items',
    titleClear: 'Clear list with unresolved items?',
    titleClearCompleted: 'Clear completed items with unresolved notices?',
    description: (count: number) =>
      `${count} overwritten item(s) have warnings or conversion notices and have not been restored yet. In-session backups will be discarded if you proceed.`,
    reviewAttention: 'Review Attention items',
    closeAnyway: 'Close anyway',
    clearAnyway: 'Clear anyway',
  },
  errors: {
    updateManifestMissing:
      'No update manifest found (a signed release may not be published yet)',
    updateNetwork:
      'Network error. Check your connection or proxy settings and try again.',
    missingFileData: 'Missing original file data',
    workerError: 'Worker execution failed',
    directoryWriteFailed: (err: string) => `Failed to write to folder: ${err}`,
  },
  notes: {
    svgRasterized: (fmt: string) => `SVG rasterized to ${fmt}`,
    gifFirstFrame: (fmt: string) => `GIF first frame converted to ${fmt}`,
    animatedKeptUnchanged: (label: string) =>
      `${label} kept unchanged (animation re-encoding unsupported)`,
    animatedFirstFrame: (label: string, fmt: string) =>
      `${label} first frame converted to ${fmt}`,
    animatedResizedFirstFrame: (label: string) =>
      `${label} resized to first frame only`,
    transparencyFlattened: 'Transparency flattened onto white for JPG',
    savedAsUnique: (name: string) =>
      `Saved as ${name} to avoid overwriting existing file`,
    animatedSkipped: 'Animated image skipped (kept untouched)',
  },
};

export type TranslationDict = {
  app: {
    title: string;
    taglineBadge: string;
    downloadDesktop: string;
    settings: string;
    close: string;
    dialogImagesFilter: string;
  };
  header: {
    updateReady: (v: string) => string;
    updateDownloading: (percent: number | null) => string;
    updateAvailable: (v: string) => string;
  };
  dropzone: {
    releaseToStart: string;
    scanning: string;
    title: string;
    subtitleDesktop: string;
    subtitleDesktopMac: string;
    subtitleWeb: string;
  };
  filters: {
    all: string;
    done: string;
    skipped: string;
    attention: string;
    attentionTitle: string;
    error: string;
    retryFailed: (count: number) => string;
    showAttention: (count: number) => string;
    showFailed: (count: number) => string;
    showAll: string;
    emptyFiltered: string;
    select: string;
    doneSelecting: string;
    selectAllInView: string;
    selectedCount: (total: number, inView: number) => string;
    restoreSelected: (count: number) => string;
    recompressSelected: (count: number) => string;
    removeSelected: (count: number) => string;
    clearSelection: string;
  };
  summary: {
    completed: (done: number, total: number) => string;
    saved: (bytes: string, ratio: string) => string;
  };
  actions: {
    addImages: string;
    addFolder: string;
    downloadZip: string;
    clearCompleted: string;
    clearCompletedTitle: string;
    clearList: string;
    stop: string;
    recompress: string;
    recompressChangedTitle: string;
  };
  row: {
    waiting: string;
    cancelled: string;
    optimal: string;
    failed: string;
    restored: string;
    compare: string;
    reveal: string;
    download: string;
    recompress: string;
    restore: string;
    remove: string;
  };
  controls: {
    width: string;
    height: string;
    auto: string;
    keepAspect: string;
    stretch: string;
    crop: string;
    strength: string;
    targetSize: string;
    strengthHintLossless: string;
    strengthHintVisual: string;
    strengthHintBalanced: string;
    strengthHintHigh: string;
    maxSizePrefix: string;
    targetSizeHint: string;
    targetFormat: string;
    originalFormat: string;
    outputPath: string;
    outputMode: string;
    originalDir: string;
    overwrite: string;
    customDir: string;
    chooseDir: string;
    clickToChooseDir: string;
    suffix: string;
    suffixExample: (name: string) => string;
    overwriteWarn: string;
    overwriteWarnTitle: string;
    heicDisabledDesktop: string;
    heicDisabledWeb: string;
    webDownload: string;
    webDirectory: string;
    webDirectoryTitle: string;
    webDirectoryUnsupported: string;
    webOverwriteDisabled: string;
    webOverwriteDisabledTitle: string;
  };
  settings: {
    title: string;
    language: string;
    languageDesc: string;
    theme: string;
    themeDesc: string;
    themeLight: string;
    themeDark: string;
    themeSystem: string;
    threads: string;
    threadsAuto: (rec: number) => string;
    threadsCount: (n: number) => string;
    threadsAutoLabel: string;
    preserveExif: string;
    preserveExifDesc: string;
    preserveIcc: string;
    preserveIccDesc: string;
    updates: string;
    currentVersion: string;
    upToDate: string;
    checkFailed: (err: string) => string;
    checking: string;
    checkNow: string;
    readyBanner: (v: string) => string;
    downloadingBanner: (v: string, percent: number | null) => string;
    availableBanner: (v: string) => string;
    restartToUpdate: string;
    viewUpdate: string;
    autoCheck: string;
    autoDownload: string;
    skippedVersion: (v: string) => string;
    unskip: string;
    webVersionLabel: (v: string) => string;
    desktopBuilds: string;
    footer: (v: string) => string;
  };
  updateModal: {
    readyTitle: string;
    errorTitle: string;
    installingTitle: string;
    availableTitle: string;
    releaseNotes: string;
    defaultNotes: string;
    statusInstalling: string;
    statusReady: string;
    statusDownloading: string;
    downloadingShort: string;
    downloadedProgress: (dl: string) => string;
    runningWarning: string;
    manualDownload: string;
    skipVersion: string;
    close: string;
    later: string;
    restarting: string;
    downloading: string;
    restartNow: string;
    retry: string;
    updateNow: string;
  };
  compare: {
    loading: string;
    original: string;
    compressed: string;
    sliderLabel: string;
    fit: string;
    zoomIn: string;
    zoomOut: string;
    panHint: string;
    restoreOriginal: string;
  };
  animatedModal: {
    title: (count: number) => string;
    description: string;
    overwriteWarning: string;
    moreFiles: (count: number) => string;
    keepFormat: string;
    keepFormatDesc: string;
    skipAnimated: string;
    skipAnimatedDesc: string;
    convertFirstFrame: string;
    convertFirstFrameDesc: string;
    cancel: string;
  };
  riskConfirmModal: {
    titleClose: string;
    titleClear: string;
    titleClearCompleted: string;
    description: (count: number) => string;
    reviewAttention: string;
    closeAnyway: string;
    clearAnyway: string;
  };
  errors: {
    updateManifestMissing: string;
    updateNetwork: string;
    missingFileData: string;
    workerError: string;
    directoryWriteFailed: (err: string) => string;
  };
  notes: {
    svgRasterized: (fmt: string) => string;
    gifFirstFrame: (fmt: string) => string;
    animatedKeptUnchanged: (label: string) => string;
    animatedFirstFrame: (label: string, fmt: string) => string;
    animatedResizedFirstFrame: (label: string) => string;
    transparencyFlattened: string;
    savedAsUnique: (name: string) => string;
    animatedSkipped: string;
  };
};
