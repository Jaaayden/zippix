<p align="center">
  <img src="./public/icon-512.png" width="96" height="96" alt="Zippix icon" />
</p>

<h1 align="center">Zippix</h1>

<p align="center">
  Fast, lightweight, open-source, <strong>100% local</strong> batch image compressor &amp; converter.<br />
  Desktop (macOS / Windows / Linux) · Browser PWA (WASM) · CLI
</p>

<p align="center">
  <a href="https://github.com/Jaaayden/zippix/releases/latest"><img alt="Latest Release" src="https://img.shields.io/github/v/release/Jaaayden/zippix?style=flat-square" /></a>
  <a href="./LICENSE"><img alt="License" src="https://img.shields.io/github/license/Jaaayden/zippix?style=flat-square" /></a>
  <a href="https://jaaayden.github.io/zippix/"><img alt="Web App" src="https://img.shields.io/badge/Web_App-Live_PWA-4f5ff6?style=flat-square" /></a>
  <img alt="Platforms" src="https://img.shields.io/badge/Platforms-macOS_%7C_Windows_%7C_Linux_%7C_Web-18181b?style=flat-square" />
</p>

<p align="center">
  <strong>English</strong> | <a href="./README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <a href="https://github.com/Jaaayden/zippix/releases/latest"><strong>Download Desktop</strong></a> ·
  <a href="https://jaaayden.github.io/zippix/">Launch Web App</a> ·
  <a href="./docs/agent-setup.md">AI Agent Setup</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#quick-start">Quick Start</a> ·
  <a href="#faq--troubleshooting">FAQ</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./docs/screenshots/en/main-dark.png" />
    <img src="./docs/screenshots/en/main-light.png" width="840" alt="Zippix batch compression interface showing compressed image savings, filter pills, and format controls" />
  </picture>
  <br />
  <em>Batch compression with instant savings summary, filter pills, and format controls — automatically adapts to light and dark themes.</em>
</p>

---

## Why Zippix?

- **100% local & private**: Zero uploads, zero ads, zero telemetry. The desktop WebView runs with `connect-src 'none'`; optional update checks are issued solely by the Rust updater plugin and can be disabled in Settings.
- **Native Rust speed & large-folder smoothness**: Multi-core `rayon` scheduling and SIMD resizing (`fast_image_resize`), zero-copy path handoff on desktop, a virtualized task list, and a custom binary `zippixthumb://` thumbnail protocol.
- **Tiny native installers**: Built on Tauri v2 reusing the OS WebView — no bundled Chromium (**6.9 MB** Windows NSIS, **8.4 MB** macOS DMG, **9.2 MB** Linux `.deb`).
- **Practical compression controls**: Strength `0`–`10` (`0` = convert / lossless, `2` = visually lossless default), target file-size binary search, anti-regression guard (*Optimal* when output is not smaller), optional EXIF preservation (Orientation normalized to `1`), and wide-gamut ICC profiles kept by default.
- **Interactive zoomable comparison**: Split-slider before/after preview modal with `Fit` / `100%` / `200%` presets, wheel zoom, and drag-to-pan inspection.
- **Built-in signed updates**: Desktop builds display version info, offer auto-check and background download toggles, show release notes & progress, and allow skipping versions; the Web PWA works offline and updates automatically.

---

## Screenshots

<table>
  <tr>
    <td width="50%" align="center">
      <img src="./docs/screenshots/en/compare-dark.png" alt="Zippix before and after comparison modal with split slider and zoom toolbar" />
      <br />
      <em>Interactive split-slider comparison with <code>Fit</code>, <code>100%</code>, and <code>200%</code> zoom inspection.</em>
    </td>
    <td width="50%" align="center">
      <img src="./docs/screenshots/en/settings-light.png" alt="Zippix settings modal showing language, appearance, worker threads, EXIF, ICC, and update options" />
      <br />
      <em>Bilingual UI, light/dark/system theme, worker threads, EXIF/ICC toggles, and update controls.</em>
    </td>
  </tr>
</table>

---

## Measured Package Sizes (`v2026.12.0`)

| Platform | Artifact | Size |
| :--- | :--- | ---: |
| **Windows (x64)** | `Zippix_2026.12.0_x64-setup.exe` (NSIS) | **7.0 MB** (`6,967,806 B`) |
| **macOS (Apple Silicon)** | `Zippix_2026.12.0_aarch64.dmg` | **8.4 MB** (`8,417,396 B`) |
| **Linux (x64)** | `Zippix_2026.12.0_amd64.deb` | **9.4 MB** (`9,383,552 B`) |
| **Linux (x64)** | `Zippix-2026.12.0-1.x86_64.rpm` | **9.4 MB** (`9,387,765 B`) |
| **Windows (x64)** | `Zippix_2026.12.0_x64_en-US.msi` | **9.6 MB** (`9,637,888 B`) |
| **Linux (x64)** | `Zippix_2026.12.0_amd64.AppImage` | **87.7 MB** (`87,665,144 B`) |
| **macOS (arm64) CLI** | `zippix-v2026.12.0-aarch64-apple-darwin.tar.gz` | **3.8 MB** (`3,750,553 B`) |
| **Linux (x64) CLI** | `zippix-v2026.12.0-x86_64-unknown-linux-gnu.tar.gz` | **5.0 MB** (`5,033,448 B`) |
| **Windows (x64) CLI** | `zippix-v2026.12.0-x86_64-pc-windows-msvc.zip` | **6.6 MB** (`6,580,335 B`) |

---

## Supported Formats & Benchmarks

Measured locally with `zippix` release CLI on **Apple M1 Max (10 cores)** at default strength **`2`** using synthetic 1920×1080 photographic/RGBA assets and a 400-path SVG. Real-world results vary with image entropy.

| Format | Engine | Same-Format Sample (1080p, `s=2`) | Saved | Time |
| :--- | :--- | :--- | ---: | ---: |
| **JPG** | `zune-jpeg` + `mozjpeg-rs` | `587.7 KB → 115.3 KB` | **-80.4%** | `258 ms` |
| **PNG** | `imagequant` v4 + `oxipng` | `3.96 MB → 546.5 KB` (RGBA) | **-86.2%** | `789 ms` |
| **WebP** | `libwebp` (native) / `@jsquash/webp` (web) | `1.30 MB → 152.7 KB` | **-88.3%** | `195 ms` |
| **AVIF** | `avif-decode` + `ravif` | PNG → AVIF: `3.96 MB → 32.7 KB` | **-99.2%** | `320 ms` |
| **HEIC** | macOS ImageIO (R/W) · `libheif` (decode) | `1.14 MB → 613.8 KB` | **-46.0%** | `241 ms` |
| **GIF** | Frame-preserving quantization & resize | Animated frames & loop retained | — | — |
| **SVG** | Pure-Rust optimizer + `resvg` rasterizer | `50.2 KB → 44.0 KB` (400 paths) | **-12.2%** | `5 ms` |

Running all 5 same-format files above (`7.04 MB` total) as a single parallel batch finished in **`789 ms`** (`1.47 MB` output, **-79.1%** saved). Converting the `3.96 MB` RGBA PNG to WebP produced `152.9 KB` (**-96.1%**) in **`198 ms`**.

| Capability | macOS (`arm64`) | Windows / Linux (`x64`) | Web PWA |
| :--- | :---: | :---: | :---: |
| JPG / PNG / GIF / SVG / WebP / AVIF | Read & Write | Read & Write | Read & Write |
| HEIC | Read & Write (native) | Read (`heic-libheif`) | Read (`libheif-js`) |
| EXIF (Orientation reset to `1`) | JPG / PNG / WebP / AVIF / HEIC | JPG / PNG / WebP / AVIF | JPG / PNG / WebP / AVIF |
| ICC Color Profile | JPG / PNG / WebP / HEIC | JPG / PNG / WebP | JPG / PNG / WebP |
| Overwrite Originals w/ Session Backup | Yes | Yes | — |

---

## Installation & Quick Start

### Setup with an AI Agent (Recommended)

Paste this prompt into your AI agent (Antigravity, Codex, Cursor, etc.):

```text
Please read https://raw.githubusercontent.com/Jaaayden/zippix/main/docs/agent-setup.md and help me install and verify Zippix.
```

If you already cloned this repository, point your agent to [`docs/agent-setup.md`](./docs/agent-setup.md). The CLI natively supports machine-readable `--json` output and `--lang en|zh` for scripting and agent workflows.

### Manual Install & Compatibility

| Platform | Download / Install | System Requirements & Notes |
| :--- | :--- | :--- |
| **macOS (`arm64`)** | `Zippix_*_aarch64.dmg` from [Releases](https://github.com/Jaaayden/zippix/releases/latest) | macOS 12.0+ (Apple Silicon). Intel (`x86_64`) desktop builds are discontinued; use the Web PWA or build from source. |
| **Windows (`x64`)** | `Zippix_*_x64-setup.exe` (NSIS) or `.msi` | Windows 10/11 with WebView2 runtime. Statically linked CRT — no separate VC++ Redistributable required. |
| **Linux (`x64`)** | `.deb` / `.rpm` / `.AppImage` | Prefer `sudo apt install ./Zippix_*_amd64.deb` or `sudo dnf install ./Zippix-*.rpm` so WebKitGTK resolves automatically. `.AppImage` needs FUSE2 or `--appimage-extract-and-run`. |
| **Web PWA** | [Open Live Web App](https://jaaayden.github.io/zippix/) | Zero install, works offline after first load. *Save to folder* requires a Chromium browser (File System Access API). |
| **CLI (`zippix`)** | Prebuilt archive on [Releases](https://github.com/Jaaayden/zippix/releases/latest) or `cargo install --git https://github.com/Jaaayden/zippix.git zippix-cli` | Standalone binaries for macOS `arm64`, Linux `x64`, and Windows `x64`. |

> [!NOTE]
> **Verification, Gatekeeper & SmartScreen:**
> - Desktop releases include minisign updater signatures (`.sig` + `latest.json`) verified by the in-app updater. GitHub Releases also shows SHA-256 digests per asset (there is no standalone `SHA256SUMS` file).
> - **macOS:** Builds are not notarized with an Apple Developer certificate. If Gatekeeper blocks first launch, move `Zippix.app` to `/Applications` and run:
>   ```bash
>   xattr -cr /Applications/Zippix.app
>   ```
> - **Windows:** Unsigned installers may trigger SmartScreen — click **More info → Run anyway** if you trust the download from GitHub Releases.

> [!IMPORTANT]
> **In-app updater limitations:** Signed in-app updates work in writable desktop installs (such as macOS `/Applications/Zippix.app` and Windows NSIS/MSI installs). They cannot replace binaries when running directly from a mounted read-only DMG, a non-writable directory, Linux `.deb`/`.rpm` system packages, or offline/restricted networks — update manually from [GitHub Releases](https://github.com/Jaaayden/zippix/releases/latest) in those cases.

### Quick Start

1. **Import**: Drop images or nested folders into the window (on macOS, you can also drop onto the Dock icon or use *Open With*).
2. **Configure**: Pick target format, strength (`0`–`10`), target file size, resize dimensions, and output mode in the bottom bar. Settings persist across restarts (*Overwrite* safely resets to *Same folder*).
3. **Compare**: Click the eye icon on any completed row to inspect the before/after split slider at `Fit`, `100%`, or `200%`.
4. **Customize**: Open **Settings** to switch language (**English** / **简体中文**), theme, worker threads, EXIF/ICC toggles, and update preferences.

#### CLI Usage

Measured on Apple M1 Max with the 5 synthetic demo assets used in the screenshots above:

```console
$ zippix ./demo -o ./out -s 2 -f webp
[OK] tiny-badge.png -> tiny-badge-zippix.webp | 293 B -> 632 B (+115.7%) | 48x48 | 7 ms
[OK] architecture-diagram.svg -> architecture-diagram-zippix.webp | 41.2 KB -> 25.1 KB (-39.1%) | 1200x720 | 68 ms
[OK] alpine-sunset.jpg -> alpine-sunset-zippix.webp | 785.0 KB -> 281.5 KB (-64.1%) | 1920x1080 | 201 ms
[OK] product-hero.webp -> product-hero-zippix.webp | 580.1 KB -> 282.8 KB (-51.2%) | 1600x1000 | 210 ms
[OK] ui-dashboard.png -> ui-dashboard-zippix.webp | 2.06 MB -> 69.3 KB (-96.7%) | 1600x1000 | 272 ms

Total: 5 done / 0 optimal / 0 failed | 3.44 MB -> 659.3 KB (saved 81.3%) | 0.27 s
```

```bash
# Same-format compression (auto-marks already-optimal files as [OPT])
zippix ./demo -o ./out -s 2

# Target maximum size of 200 KB while preserving EXIF (Orientation reset to 1)
zippix ./photos --target-kb 200 --preserve-exif

# Emit structured JSON (for scripts & AI agents) or switch output language
zippix ./photos/alpine-sunset.jpg --target-kb 200 --json
zippix ./photos --lang zh
```

<details>
<summary>Keyboard shortcuts</summary>

| Shortcut | Scope | Action |
| :--- | :--- | :--- |
| <kbd>⌘O</kbd> / <kbd>Ctrl+O</kbd> | Main window | Add images |
| <kbd>⇧⌘O</kbd> / <kbd>Ctrl+Shift+O</kbd> | Main window (Desktop) | Add folder |
| <kbd>⌘,</kbd> / <kbd>Ctrl+,</kbd> | Main window | Open Settings |
| <kbd>0</kbd> / <kbd>1</kbd> / <kbd>2</kbd> | Compare modal | Zoom to `Fit` / `100%` / `200%` |
| <kbd>+</kbd> / <kbd>-</kbd> | Compare modal | Zoom in / out by 25% |
| Double-click | Compare modal | Toggle `Fit` and `100%` |
| Scroll wheel | Compare modal | Smooth zoom |
| <kbd>Esc</kbd> | Modals | Close active modal |

</details>

---

## Privacy & Security

- **Local storage**: All image decoding, resizing, and encoding stay on your device. Thumbnails remain in memory only; *Overwrite* mode keeps temporary session backups in the OS temp directory and cleans them up when clearing the list or closing the app. Settings are saved locally to:
  - macOS: `~/Library/Application Support/io.github.jaaayden.zippix/settings.json`
  - Windows: `%APPDATA%\io.github.jaaayden.zippix\settings.json`
  - Linux: `~/.config/io.github.jaaayden.zippix/settings.json`
  - Web PWA: browser `localStorage` (`zippix_web_settings_v1`)
- **Credentials & metadata**: No accounts, logins, or API keys are required. EXIF metadata (camera info & GPS) is **stripped by default**; when enabled, Orientation is normalized to `1` to prevent double rotation. ICC color profiles are kept by default.
- **Network & telemetry**: Zero image uploads, zero ads, zero analytics. The desktop WebView enforces `connect-src 'none'`; the only optional network request is `tauri-plugin-updater` fetching static `latest.json` from GitHub Releases (sending no user data, disableable in Settings). The Web PWA runs fully offline once cached.

---

## Documentation & FAQ

- [AI Agent Installation Playbook (`docs/agent-setup.md`)](./docs/agent-setup.md) — automated install, Gatekeeper handling, and non-destructive verification steps.
- [GitHub Releases](https://github.com/Jaaayden/zippix/releases) — installers, standalone CLI archives, updater manifests, and SHA-256 digests.
- [Live Web PWA](https://jaaayden.github.io/zippix/) — browser-local edition with offline caching.

### FAQ & Troubleshooting

<details>
<summary>Expand troubleshooting table</summary>

| Symptom | Platform | Fix |
| :--- | :--- | :--- |
| *"Zippix is damaged and can't be opened"* / unverified developer | macOS | Move `Zippix.app` to `/Applications` and run `xattr -cr /Applications/Zippix.app`. |
| Intel Mac (`x86_64`) installer missing | macOS | Prebuilt Intel desktop installers are discontinued; use the [Web PWA](https://jaaayden.github.io/zippix/) or build from source. |
| SmartScreen warns on first launch | Windows | Click **More info → Run anyway** (releases are not EV-signed). |
| AppImage fails to launch | Linux | Run `chmod +x Zippix_*.AppImage`; install FUSE2 (`libfuse2t64`/`libfuse2`) or launch with `--appimage-extract-and-run`. |
| Blank window or missing WebKit libs | Linux | Prefer `.deb` / `.rpm` via `apt` / `dnf` so system WebKitGTK dependencies resolve automatically. |
| HEIC output option is disabled | Windows / Linux / Web | Native HEIC encoding uses Apple ImageIO (macOS only). Choose WebP, AVIF, JPG, or PNG on other platforms. |
| Row shows **Optimal** instead of a savings % | All | Anti-regression guard kept the original file because re-encoding did not shrink it. |
| In-app update fails or cannot replace app | Desktop | Check network access to `github.com`, confirm the install path is writable, or download manually from [Releases](https://github.com/Jaaayden/zippix/releases/latest). |

</details>

---

## Development & Contributing

<details>
<summary>Build from source (developers)</summary>

Requires Rust (stable), Node.js 22+, `pnpm`, and `wasm-pack` (`wasm32-unknown-unknown` target for web builds). On Linux/Windows, add `--features heic-libheif` when building desktop/CLI targets to enable HEIC decoding (requires system `libheif` and `nasm`).

```bash
pnpm install
cargo test --workspace --exclude zippix-wasm
cargo run --release -p zippix-cli -- ./photos -s 2 -f webp
pnpm tauri dev
pnpm tauri:build:unsigned   # local desktop build without updater signing key
pnpm build:wasm && pnpm build:web
```

</details>

### Contributing

Zippix is maintained solo, and feedback is genuinely appreciated:

- Found a bug or have an idea? Open a [GitHub Issue](https://github.com/Jaaayden/zippix/issues) (sample images that reproduce the issue help a lot).
- Pull requests are welcome — for larger changes, please open an Issue first to discuss direction.
- Before opening a PR, run the same checks as CI:
  ```bash
  cargo test --workspace --exclude zippix-wasm
  cargo clippy --workspace --exclude zippix-wasm --all-targets -- -D warnings
  pnpm typecheck
  ```

---

## Acknowledgements

- **Inspiration**: [TuYa (图压)](https://tuya.xinxiao.tech/) — Zippix's clean single-window drag-and-drop workflow, strength/target-size controls, and focused UX are directly inspired by TuYa.
- **Frameworks & UI**: [Tauri v2](https://tauri.app/), [React](https://react.dev/), [Vite](https://vite.dev/), [Tailwind CSS](https://tailwindcss.com/).
- **Codecs & Core Engine**: `mozjpeg-rs`, `zune-jpeg`, `imagequant`, `oxipng`, `libwebp` / `@jsquash/webp`, `ravif`, `avif-decode`, `libheif` / `libheif-js`, `fast_image_resize`, `resvg`, `kamadak-exif`, `rayon`, and `fflate`.
- **Icons**: [Lucide](https://lucide.dev/) (`lucide-react`, ISC License). The Zippix app icon is drawn natively in [`design/AppIcon.swift`](./design/AppIcon.swift).

---

## License

Licensed under [GPL-3.0-or-later](./LICENSE).

You may freely use, modify, and redistribute Zippix for personal or commercial purposes; if you distribute modified versions or derivative works, you must share the corresponding source code under a compatible GPL-3.0-or-later license. All workspace crates (`zippix-core`, `zippix-cli`, `zippix-wasm`, and `zippix-desktop`) share this same license.
