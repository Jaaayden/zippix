[English](./README.md) | **简体中文**

<p align="center">
  <img src="./public/icon-512.png" width="96" height="96" alt="Zippix 图标" />
</p>

<h1 align="center">Zippix（疾压）</h1>

<p align="center">
  开源、高速、体积小巧、<strong>100% 纯本地</strong>的批量图片压缩与格式转换工具。<br/>
  桌面端（macOS / Windows / Linux） · 浏览器网页版（PWA / WASM） · 命令行 CLI
</p>

<p align="center">
  <a href="https://github.com/Jaaayden/zippix/releases/latest"><img alt="最新版本" src="https://img.shields.io/github/v/release/Jaaayden/zippix?style=flat-square" /></a>
  <a href="./LICENSE"><img alt="开源协议" src="https://img.shields.io/github/license/Jaaayden/zippix?style=flat-square" /></a>
  <a href="https://jaaayden.github.io/zippix/"><img alt="在线网页版" src="https://img.shields.io/badge/Web_App-在线使用-4f5ff6?style=flat-square" /></a>
  <img alt="支持平台" src="https://img.shields.io/badge/平台-macOS_%7C_Windows_%7C_Linux_%7C_Web-18181b?style=flat-square" />
</p>

<p align="center">
  <a href="https://github.com/Jaaayden/zippix/releases/latest"><strong>下载桌面端</strong></a> ·
  <a href="https://jaaayden.github.io/zippix/"><strong>打开网页版</strong></a> ·
  <a href="./docs/agent-setup.md"><strong>AI Agent 安装引导</strong></a>
</p>

---

## 核心特色

- **100% 本地与隐私安全**：零图片上传、零广告、零埋点。桌面端 WebView 已启用 `connect-src 'none'`；可选的版本检查仅通过 Rust 更新插件发起，可在设置中关闭。
- **Rust 原生多核速度**：`rayon` 并行调度 + `fast_image_resize` SIMD 缩放，桌面端直接传递文件路径零拷贝；任务列表采用虚拟滚动与按需缩略图加载，大目录也流畅。
- **小巧原生体积**：基于 Tauri v2 复用系统 WebView，不打包 Chromium。
- **克制且实用的压缩控制**：压缩强度 `0`–`10`（`0` = 只转格式 / 尽量无损，`2` = 视觉无损默认）、目标文件大小二分逼近、防负优化保护（未变小自动标记「已是最优」），以及真实 **EXIF 回写（方向自动重置为 `1`）** 与 **ICC 宽色域色彩配置保留**。
- **内置签名应用内更新**：桌面端清晰显示版本号，支持启动自动检查、后台静默下载、更新日志与进度条弹窗，以及跳过指定版本。

---

## 实测安装包体积（`v0.2.1`）

| 平台 | 安装包 / 产物 | 实测大小 |
| :--- | :--- | ---: |
| **Windows (x64)** | `Zippix_0.2.1_x64-setup.exe`（NSIS） | **6.9 MB**（`6,937,396 B`） |
| **macOS (Apple Silicon)** | `Zippix_0.2.1_aarch64.dmg` | **8.4 MB**（`8,379,985 B`） |
| **Linux (x64)** | `Zippix_0.2.1_amd64.deb` | **9.2 MB**（`9,195,580 B`） |
| **Linux (x64)** | `Zippix-0.2.1-1.x86_64.rpm` | **9.2 MB**（`9,201,277 B`） |
| **Windows (x64)** | `Zippix_0.2.1_x64_en-US.msi` | **9.6 MB**（`9,596,928 B`） |
| **Linux (x64)** | `Zippix_0.2.1_amd64.AppImage` | **87.5 MB**（`87,509,496 B`） |
| **macOS (arm64) CLI** | `zippix-v0.2.1-aarch64-apple-darwin.tar.gz` | **3.7 MB**（`3,740,389 B`） |
| **Linux (x64) CLI** | `zippix-v0.2.1-x86_64-unknown-linux-gnu.tar.gz` | **5.0 MB**（`5,022,912 B`） |
| **Windows (x64) CLI** | `zippix-v0.2.1-x86_64-pc-windows-msvc.zip` | **6.6 MB**（`6,569,873 B`） |

---

## 支持格式与实测基准

以下数据在本机 **Apple M1 Max（10 核）** 使用 `zippix` release CLI、默认强度 **`2`**、1920×1080 合成照片/RGBA 样张及 400 路径 SVG 实测得出；实际效果会因图片内容复杂度不同而有差异。

| 格式 | 核心引擎 | 同格式实测（1080p, `s=2`） | 体积变化 | 耗时 |
| :--- | :--- | :--- | ---: | ---: |
| **JPG** | `zune-jpeg` + `mozjpeg-rs` | `587.7 KB → 115.3 KB` | **-80.4%** | `258 ms` |
| **PNG** | `imagequant` v4 + `oxipng` | `3.96 MB → 546.5 KB`（RGBA） | **-86.2%** | `789 ms` |
| **WebP** | `libwebp`（原生）/ `@jsquash/webp`（网页） | `1.30 MB → 152.7 KB` | **-88.3%** | `195 ms` |
| **AVIF** | `avif-decode` + `ravif` | PNG → AVIF：`3.96 MB → 32.7 KB` | **-99.2%** | `320 ms` |
| **HEIC** | macOS ImageIO（读写）· `libheif`（解码） | `1.14 MB → 613.8 KB` | **-46.0%** | `241 ms` |
| **GIF** | 保留动图帧与循环次数 | 支持缩放与调色板量化 | — | — |
| **SVG** | 纯 Rust 矢量精简 + `resvg` 栅格化 | `50.2 KB → 44.0 KB`（400 路径） | **-12.2%** | `5 ms` |

上述 5 张同格式文件（共 `7.04 MB`）并行批处理总耗时 **`789 ms`**，输出 `1.47 MB`（共节省 **79.1%**）；将 `3.96 MB` 的 RGBA PNG 转为 WebP 仅需 **`198 ms`**（输出 `152.9 KB`，节省 **96.1%**）。

| 能力 | macOS (`arm64`) | Windows / Linux (`x64`) | 网页版 PWA |
| :--- | :---: | :---: | :---: |
| JPG / PNG / GIF / SVG / WebP / AVIF | 读写 | 读写 | 读写 |
| HEIC | 读写（系统原生） | 解码（`heic-libheif`） | 解码（`libheif-js`） |
| EXIF 回写（方向重置为 `1`） | JPG / PNG / WebP / AVIF / HEIC | JPG / PNG / WebP / AVIF | JPG / PNG / WebP / AVIF |
| ICC 色彩配置保留 | JPG / PNG / WebP / HEIC | JPG / PNG / WebP | JPG / PNG / WebP |
| 覆盖原文件（会话内备份） | 支持 | 支持 | — |

---

## 使用 AI Agent 安装（推荐）

将下面一句话发给你的 AI Agent（Antigravity、Codex、Claude Code、Cursor 等）：

```text
请阅读 https://raw.githubusercontent.com/Jaaayden/zippix/main/docs/agent-setup.md 并帮我安装和验证 Zippix。
```

若已克隆仓库，直接让 Agent 阅读 [`docs/agent-setup.md`](./docs/agent-setup.md)。

---

## 手动安装与快速上手

1. 前往 [GitHub Releases](https://github.com/Jaaayden/zippix/releases/latest) 下载对应平台安装包，或直接打开免安装的 [在线网页版](https://jaaayden.github.io/zippix/)。
2. 按平台安装并启动：
   - **macOS (`arm64`)**：打开 DMG，将 `Zippix.app` 拖入 `/Applications/`。
   - **Windows (`x64`)**：运行 `.exe`（NSIS）或 `.msi` 安装包。
   - **Linux (`x64`)**：执行 `sudo apt install ./Zippix_*_amd64.deb`、`sudo dnf install ./Zippix-*.rpm`，或 `chmod +x Zippix_*.AppImage && ./Zippix_*.AppImage`。
3. 拖入图片或多级文件夹（也可直接拖到程序坞图标或通过右键「打开方式」导入），在底部设置目标格式、强度（`0`–`10`）、目标大小或尺寸；参数会自动持久化（为防误操作，重启后「覆盖原文件」会自动回退为「原文件夹」）。
4. 在「设置」中切换界面语言（**English** / **简体中文**）、外观主题、并发线程、EXIF / ICC 保留以及应用内更新偏好。

> [!NOTE]
> **macOS 首次打开提示：** 当前 macOS 版本暂未使用 Apple Developer 证书公证。若被 Gatekeeper 拦截，将 `Zippix.app` 移入 `/Applications` 后执行：
> ```bash
> xattr -cr /Applications/Zippix.app
> ```
> 已停止发布 Intel Mac (`x86_64`) 桌面端安装包，Intel 用户可直接使用网页版或从源码构建。

### CLI 常用示例

```bash
# 递归压缩为 WebP（强度 2），并在输出目录保留原文件夹层级
zippix ./photos -o ./out -s 2 -f webp

# 目标不超过 200 KB，并回写 EXIF（方向自动归一化为 1）
zippix ./photos --target-kb 200 --preserve-exif

# 输出结构化 JSON（便于脚本/Agent 调用），或切换中文输出
zippix ./photos --json
zippix ./photos --lang zh
```

<details>
<summary>从源码构建（开发者）</summary>

前置依赖：Rust（stable）、Node.js 22+、`pnpm` 及 `wasm-pack`（构建网页版需 `wasm32-unknown-unknown` target）。

```bash
pnpm install
cargo test --workspace --exclude zippix-wasm
cargo run --release -p zippix-cli -- ./photos -s 2 -f webp
pnpm tauri dev
pnpm tauri:build:unsigned   # 本地无更新签名私钥时调试构建
pnpm build:wasm && pnpm build:web
```

</details>

## 开源协议

[GPL-3.0-or-later](./LICENSE)
