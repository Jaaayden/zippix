# Zippix Installation Guide for AI Agents

This playbook guides an AI agent (Antigravity, Codex, Claude Code, Cursor, etc.) through installing and verifying [Zippix](https://github.com/Jaaayden/zippix) cleanly in one pass.

## Agent Rules

- **Respond in the user's language.** Keep CLI flags, filenames, URLs, and commands verbatim.
- **No unnecessary questions.** Auto-detect OS and CPU architecture first, then confirm only which edition(s) the user wants (Desktop app, CLI, or Web PWA).
- **Respect macOS Gatekeeper consent.** The macOS desktop app is not Apple-notarized yet; explain `xattr -cr /Applications/Zippix.app` clearly and only run it after the user confirms.
- **Non-destructive verification only.** Never overwrite user images during setup checks; test only in a temporary directory and clean it up afterward.
- **No secrets involved.** Zippix runs 100% locally and never requires accounts, API keys, or cloud uploads.

---

## Step 1: Detect Environment & Choose Edition

1. Detect the user's OS and architecture:
   - macOS / Linux: `uname -s && uname -m`
   - Windows (PowerShell): `$env:OS; $env:PROCESSOR_ARCHITECTURE`
2. Check if the user wants one or more of:
   - **Desktop app** (recommended for drag-and-drop batch workflows)
   - **CLI (`zippix`)** (for terminal scripts, CI, or agent automation)
   - **Web PWA** (zero install — <https://jaaayden.github.io/zippix/>)
3. Query the latest GitHub Release tag (read-only):
   - Via `gh` if available: `gh release view --repo Jaaayden/zippix --json tagName,assets`
   - Or GitHub API: `https://api.github.com/repos/Jaaayden/zippix/releases/latest`

---

## Step 2: Install Per Platform

### Desktop App

| Platform | Asset to Download | Install Action |
| :--- | :--- | :--- |
| **macOS (Apple Silicon `arm64`)** | `Zippix_*_aarch64.dmg` | Mount DMG, copy `Zippix.app` to `/Applications/`, then unmount. |
| **Windows (`x64`)** | `Zippix_*_x64-setup.exe` (or `.msi`) | Run installer (or `msiexec /i <file>.msi`). |
| **Linux (`x64`, Debian/Ubuntu)** | `Zippix_*_amd64.deb` | `sudo apt install ./Zippix_*_amd64.deb` |
| **Linux (`x64`, Fedora/RHEL)** | `Zippix-*.x86_64.rpm` | `sudo dnf install ./Zippix-*.x86_64.rpm` |
| **Linux (`x64`, portable)** | `Zippix_*_amd64.AppImage` | `chmod +x Zippix_*_amd64.AppImage && ./Zippix_*_amd64.AppImage` |

> [!NOTE]
> **macOS Intel (`x86_64`)** desktop installers are no longer published. Intel Mac users can use the [Web PWA](https://jaaayden.github.io/zippix/) or build locally from source.

> [!IMPORTANT]
> **macOS Gatekeeper:** Because Zippix is not signed with an Apple Developer certificate, macOS may show *"Zippix is damaged and can't be opened"* or *"cannot be opened because the developer cannot be verified"*. After moving `Zippix.app` to `/Applications/` and getting the user's confirmation, run:
> ```bash
> xattr -cr /Applications/Zippix.app
> ```

### Standalone CLI (`zippix`)

1. **From GitHub Releases (when CLI assets are present for the tag):**
   - macOS (`arm64`): download `zippix-<tag>-aarch64-apple-darwin.tar.gz`, extract, move `zippix` to `~/.local/bin/` (or `/usr/local/bin/`), and `chmod +x`.
   - Linux (`x64`): download `zippix-<tag>-x86_64-unknown-linux-gnu.tar.gz`, extract, move `zippix` to `~/.local/bin/`, and `chmod +x`.
   - Windows (`x64`): download `zippix-<tag>-x86_64-pc-windows-msvc.zip`, extract `zippix.exe` to a directory on `PATH`.
2. **Or build from source with Cargo (works on any platform with Rust stable):**
   ```bash
   cargo install --git https://github.com/Jaaayden/zippix.git zippix-cli
   ```
   *(Optional on Linux/Windows with `libheif` installed: add `--features heic-libheif`.)*

---

## Step 3: Verify Installation (Non-Destructive)

1. **Desktop app:**
   - macOS: confirm `/Applications/Zippix.app` exists (`ls -d /Applications/Zippix.app`) and launch via `open -a Zippix`.
   - Linux: verify package (`dpkg -s zippix` / `rpm -q zippix`) or executable permission on `.AppImage`.
   - Windows: verify installer exited cleanly and shortcut/executable exists.
2. **CLI:**
   ```bash
   zippix --version
   zippix --help
   ```
   Confirm `zippix --help` shows `--lang`, `--json`, `--preserve-exif`, `--strip-icc`, and `--flatten`.
3. **Optional smoke check:** Only if the user asks, compress a single temporary SVG or PNG inside `/tmp/zippix-smoke/` using `--json`, verify valid JSON output, then delete `/tmp/zippix-smoke/`.

---

## Step 4: Troubleshooting

| Symptom | Cause / Fix |
| :--- | :--- |
| macOS blocks opening `Zippix.app` | Run `xattr -cr /Applications/Zippix.app` (with user consent) after copying to `/Applications`. |
| `zippix: command not found` | Add `~/.local/bin` or `~/.cargo/bin` (or Windows folder) to `PATH`, then open a new shell. |
| Linux AppImage fails to launch | Run `chmod +x <file>.AppImage`; ensure FUSE2 (`libfuse2t64` / `libfuse2`) or run with `--appimage-extract-and-run`. |
| Linux WebKit blank window or missing libs | Prefer `.deb` / `.rpm` via `apt` / `dnf` so system WebKitGTK dependencies resolve automatically. |
| HEIC encoding disabled | Native HEIC encoding is macOS-only (via Apple ImageIO). On Windows/Linux/Web, select WebP, AVIF, JPG, or PNG. |
| In-app updater fails | Check network access to `github.com`, or download the latest release manually from GitHub Releases. |

---

## Step 5: Final Summary

Provide a concise summary with:
- Installed edition(s) and version tag
- Install path (and whether `xattr -cr` was applied on macOS)
- Web PWA URL (<https://jaaayden.github.io/zippix/>)
- 2–3 quick CLI examples if the CLI was installed:
  ```bash
  zippix ./photos -o ./out -s 2 -f webp
  zippix ./photos --preserve-exif --json
  zippix ./photos --lang zh
  ```
