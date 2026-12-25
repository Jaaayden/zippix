**English** | [简体中文](./README.zh-CN.md)

<p align="center">
  <img src="./public/icon-512.png" width="96" height="96" alt="Zippix icon" />
</p>

<h1 align="center">Zippix</h1>

<p align="center">
  Fast, lightweight, open-source, <strong>100% local</strong> batch image compressor &amp; converter.<br/>
  Desktop (macOS / Windows / Linux) · Browser PWA (WASM) · CLI
</p>

<p align="center">
  <a href="https://github.com/Jaaayden/zippix/releases/latest"><img alt="Latest Release" src="https://img.shields.io/github/v/release/Jaaayden/zippix?style=flat-square" /></a>
  <a href="./LICENSE"><img alt="License" src="https://img.shields.io/github/license/Jaaayden/zippix?style=flat-square" /></a>
  <a href="https://jaaayden.github.io/zippix/"><img alt="Web App" src="https://img.shields.io/badge/Web_App-Live_PWA-4f5ff6?style=flat-square" /></a>
  <img alt="Platforms" src="https://img.shields.io/badge/Platforms-macOS_%7C_Windows_%7C_Linux_%7C_Web-18181b?style=flat-square" />
</p>

<p align="center">
  <a href="https://github.com/Jaaayden/zippix/releases/latest"><strong>Download Desktop</strong></a> ·
  <a href="https://jaaayden.github.io/zippix/"><strong>Launch Web App</strong></a> ·
  <a href="./docs/agent-setup.md"><strong>AI Agent Setup</strong></a>
</p>

---

## Why Zippix?

- **100% local & private**: Zero uploads, zero ads, zero telemetry. The desktop WebView runs with `connect-src 'none'`; optional update checks are issued solely by the Rust updater plugin and can be disabled in Settings.
- **Native Rust speed**: Multi-core `rayon` scheduling and SIMD resizing (`fast_image_resize`), zero-copy path handoff on desktop, and a virtualized list that stays smooth on large nested folders.
- **Small native installers**: Built on Tauri v2 using the OS WebView — no bundled Chromium.
- **Smart compression defaults**: Strength `0`–`10` (`0` = convert / lossless, `2` = visually lossless default), target file-size binary search, anti-regression guard (*Optimal* when output is not smaller), and optional EXIF (with Orientation reset to `1`) + ICC color profile preservation.
- **Built-in signed updates**: Desktop builds show version info, support auto-check / background download toggles, display release notes & progress, and allow skipping versions.

---

## Measured Package Sizes (`v0.2.1`)

| Platform | Artifact | Size |
| :--- | :--- | ---: |
| **Windows (x64)** | `Zippix_0.2.1_x64-setup.exe` (NSIS) | **6.9 MB** (`6,937,396 B`) |
| **macOS (Apple Silicon)** | `Zippix_0.2.1_aarch64.dmg` | **8.4 MB** (`8,379,985 B`) |
| **Linux (x64)** | `Zippix_0.2.1_amd64.deb` | **9.2 MB** (`9,195,580 B`) |
| **Linux (x64)** | `Zippix-0.2.1-1.x86_64.rpm` | **9.2 MB** (`9,201,277 B`) |
| **Windows (x64)** | `Zippix_0.2.1_x64_en-US.msi` | **9.6 MB** (`9,596,928 B`) |
| **Linux (x64)** | `Zippix_0.2.1_amd64.AppImage` | **87.5 MB** (`87,509,496 B`) |
| **macOS (arm64) CLI** | `zippix-v0.2.1-aarch64-apple-darwin.tar.gz` | **3.7 MB** (`3,740,389 B`) |
| **Linux (x64) CLI** | `zippix-v0.2.1-x86_64-unknown-linux-gnu.tar.gz` | **5.0 MB** (`5,022,912 B`) |
| **Windows (x64) CLI** | `zippix-v0.2.1-x86_64-pc-windows-msvc.zip` | **6.6 MB** (`6,569,873 B`) |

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

## Setup with an AI Agent (Recommended)

Paste this prompt into your AI agent (Antigravity, Codex, Claude Code, Cursor, etc.):

```text
Please read https://raw.githubusercontent.com/Jaaayden/zippix/main/docs/agent-setup.md and help me install and verify Zippix.
```

If you already cloned this repository, point your agent to [`docs/agent-setup.md`](./docs/agent-setup.md).

---

## Manual Install & Quick Start

1. Download the installer for your platform from [GitHub Releases](https://github.com/Jaaayden/zippix/releases/latest) (or open the [Web PWA](https://jaaayden.github.io/zippix/) directly with no installation).
2. Install and launch:
   - **macOS (`arm64`)**: Drag `Zippix.app` from the DMG into `/Applications/`.
   - **Windows (`x64`)**: Run the `.exe` (NSIS) or `.msi` installer.
   - **Linux (`x64`)**: Install with `sudo apt install ./Zippix_*_amd64.deb`, `sudo dnf install ./Zippix-*.rpm`, or `chmod +x Zippix_*.AppImage && ./Zippix_*.AppImage`.
3. Drop images or nested folders (or onto the macOS Dock icon / via *Open With*). Choose format, strength (`0`–`10`), target size, or dimensions in the bottom bar; settings persist across restarts (with *Overwrite* safely reset to *Same folder*).
4. Switch language (**English** / **简体中文**), theme, threads, EXIF/ICC toggles, and update preferences in **Settings**.

> [!NOTE]
> **macOS Gatekeeper:** The macOS build is not notarized with an Apple Developer certificate. If macOS blocks first launch, move `Zippix.app` to `/Applications` and run:
> ```bash
> xattr -cr /Applications/Zippix.app
> ```
> Intel Mac (`x86_64`) installers are discontinued; use the Web PWA or build from source.

### CLI Usage

```bash
# Compress a folder recursively to WebP at strength 2, mirroring subdirectories
zippix ./photos -o ./out -s 2 -f webp

# Hit a maximum size of 200 KB while preserving EXIF (orientation normalized)
zippix ./photos --target-kb 200 --preserve-exif

# Emit structured JSON (for scripts & AI agents) or switch output language
zippix ./photos --json
zippix ./photos --lang zh
```

<details>
<summary>Build from source (developers)</summary>

Requires Rust (stable), Node.js 22+, `pnpm`, and `wasm-pack` (`wasm32-unknown-unknown` target for web builds).

```bash
pnpm install
cargo test --workspace --exclude zippix-wasm
cargo run --release -p zippix-cli -- ./photos -s 2 -f webp
pnpm tauri dev
pnpm tauri:build:unsigned   # local desktop build without updater signing key
pnpm build:wasm && pnpm build:web
```

</details>

## License

[GPL-3.0-or-later](./LICENSE)
