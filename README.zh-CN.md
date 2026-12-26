<p align="center">
  <img src="./public/icon-512.png" width="96" height="96" alt="Zippix 图标" />
</p>

<h1 align="center">Zippix（疾压）</h1>

<p align="center">
  开源、高速、体积小巧、<strong>100% 纯本地</strong>的批量图片压缩与格式转换工具。<br />
  桌面端（macOS / Windows / Linux） · 浏览器网页版（PWA / WASM） · 命令行 CLI
</p>

<p align="center">
  <a href="https://github.com/Jaaayden/zippix/releases/latest"><img alt="最新版本" src="https://img.shields.io/github/v/release/Jaaayden/zippix?style=flat-square" /></a>
  <a href="./LICENSE"><img alt="开源协议" src="https://img.shields.io/github/license/Jaaayden/zippix?style=flat-square" /></a>
  <a href="https://jaaayden.github.io/zippix/"><img alt="在线网页版" src="https://img.shields.io/badge/Web_App-在线使用-4f5ff6?style=flat-square" /></a>
  <img alt="支持平台" src="https://img.shields.io/badge/平台-macOS_%7C_Windows_%7C_Linux_%7C_Web-18181b?style=flat-square" />
</p>

<p align="center">
  <a href="./README.md">English</a> | <strong>简体中文</strong>
</p>

<p align="center">
  <a href="https://github.com/Jaaayden/zippix/releases/latest"><strong>下载桌面端</strong></a> ·
  <a href="https://jaaayden.github.io/zippix/">打开网页版</a> ·
  <a href="./docs/agent-setup.md">AI Agent 安装引导</a> ·
  <a href="#界面预览">界面预览</a> ·
  <a href="#快速上手">快速上手</a> ·
  <a href="#常见问题与排错">常见问题</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./docs/screenshots/zh/main-dark.png" />
    <img src="./docs/screenshots/zh/main-light.png" width="840" alt="Zippix 批量压缩主界面，展示节省汇总、状态筛选与格式参数控制栏" />
  </picture>
  <br />
  <em>批量压缩实时汇总节省体积，内置状态筛选与格式参数控制，并自动跟随深浅色主题切换。</em>
</p>

---

## 为什么选 Zippix？

- **100% 本地与隐私安全**：零图片上传、零广告、零埋点。桌面端 WebView 强制启用 `connect-src 'none'`；可选的版本检查仅通过 Rust 更新插件发起，可在设置中关闭。
- **Rust 原生多核速度与大目录流畅度**：`rayon` 并行调度 + `fast_image_resize` SIMD 缩放，桌面端直接传递文件路径零拷贝，配合虚拟滚动任务列表与自定义 `zippixthumb://` 二进制缩略图协议。
- **小巧原生体积**：基于 Tauri v2 复用系统 WebView，不打包 Chromium（Windows NSIS **6.9 MB**、macOS DMG **8.4 MB**、Linux `.deb` **9.2 MB**）。
- **克制且实用的压缩控制**：压缩强度 `0`–`10`（`0` = 只转格式 / 尽量无损，`2` = 视觉无损默认）、目标文件大小二分逼近、防负优化保护（未变小自动标记「已是最优」），以及可选 **EXIF 回写（方向自动重置为 `1`）** 与默认保留 **ICC 宽色域色彩配置**。
- **可缩放的前后对比**：内置左右分割滑块预览弹窗，支持 `适应 / 100% / 200%` 预设、滚轮缩放与拖拽平移检视细节。
- **内置签名应用内更新**：桌面端清晰显示版本号，支持启动自动检查、后台静默下载、更新日志与进度条弹窗及跳过指定版本；网页版 PWA 支持离线使用与自动更新。

---

## 界面预览

<table>
  <tr>
    <td width="50%" align="center">
      <img src="./docs/screenshots/zh/compare-dark.png" alt="Zippix 前后对比弹窗，带左右分割滑块与缩放工具栏" />
      <br />
      <em>交互式左右滑块对比，支持 <code>适应</code>、<code>100%</code>、<code>200%</code> 像素级缩放检视。</em>
    </td>
    <td width="50%" align="center">
      <img src="./docs/screenshots/zh/settings-light.png" alt="Zippix 设置弹窗，包含语言、外观、线程数、EXIF/ICC 与更新选项" />
      <br />
      <em>中英双语界面、浅色/深色/跟随系统外观、并发线程、EXIF/ICC 与更新偏好设置。</em>
    </td>
  </tr>
</table>

---

## 实测安装包体积（`v2026.12.0`）

| 平台 | 安装包 / 产物 | 实测大小 |
| :--- | :--- | ---: |
| **Windows (x64)** | `Zippix_2026.12.0_x64-setup.exe`（NSIS） | **7.0 MB**（`6,967,806 B`） |
| **macOS (Apple Silicon)** | `Zippix_2026.12.0_aarch64.dmg` | **8.4 MB**（`8,417,396 B`） |
| **Linux (x64)** | `Zippix_2026.12.0_amd64.deb` | **9.4 MB**（`9,383,552 B`） |
| **Linux (x64)** | `Zippix-2026.12.0-1.x86_64.rpm` | **9.4 MB**（`9,387,765 B`） |
| **Windows (x64)** | `Zippix_2026.12.0_x64_en-US.msi` | **9.6 MB**（`9,637,888 B`） |
| **Linux (x64)** | `Zippix_2026.12.0_amd64.AppImage` | **87.7 MB**（`87,665,144 B`） |
| **macOS (arm64) CLI** | `zippix-v2026.12.0-aarch64-apple-darwin.tar.gz` | **3.8 MB**（`3,750,553 B`） |
| **Linux (x64) CLI** | `zippix-v2026.12.0-x86_64-unknown-linux-gnu.tar.gz` | **5.0 MB**（`5,033,448 B`） |
| **Windows (x64) CLI** | `zippix-v2026.12.0-x86_64-pc-windows-msvc.zip` | **6.6 MB**（`6,580,335 B`） |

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

## 安装与快速上手

### 使用 AI Agent 安装（推荐）

将下面一句话发给你的 AI Agent（Antigravity、Codex、Cursor 等）：

```text
请阅读 https://raw.githubusercontent.com/Jaaayden/zippix/main/docs/agent-setup.md 并帮我安装和验证 Zippix。
```

若已克隆仓库，直接让 Agent 阅读 [`docs/agent-setup.md`](./docs/agent-setup.md)。CLI 原生支持机器可读的 `--json` 输出与 `--lang en|zh` 语言切换，便于脚本与 Agent 自动化调用。

### 手动安装与兼容性

| 平台 | 下载 / 安装方式 | 系统要求与说明 |
| :--- | :--- | :--- |
| **macOS (`arm64`)** | 从 [Releases](https://github.com/Jaaayden/zippix/releases/latest) 下载 `Zippix_*_aarch64.dmg` | macOS 12.0+（Apple Silicon）。已停发 Intel (`x86_64`) 桌面端安装包，Intel 用户可使用网页版或从源码构建。 |
| **Windows (`x64`)** | 运行 `Zippix_*_x64-setup.exe`（NSIS）或 `.msi` | Windows 10/11，依赖系统 WebView2。已静态链接 CRT，无需额外安装 VC++ 运行库。 |
| **Linux (`x64`)** | `.deb` / `.rpm` / `.AppImage` | 推荐 `sudo apt install ./Zippix_*_amd64.deb` 或 `sudo dnf install ./Zippix-*.rpm` 自动解析 WebKitGTK 依赖。`.AppImage` 需 FUSE2 或 `--appimage-extract-and-run`。 |
| **网页版 PWA** | [打开在线网页版](https://jaaayden.github.io/zippix/) | 免安装，首次加载后支持离线。「保存到文件夹」需 Chromium 系浏览器（File System Access API）。 |
| **CLI (`zippix`)** | 从 [Releases](https://github.com/Jaaayden/zippix/releases/latest) 下载预编译归档，或 `cargo install --git https://github.com/Jaaayden/zippix.git zippix-cli` | 提供 macOS `arm64`、Linux `x64`、Windows `x64` 独立可执行文件。 |

> [!NOTE]
> **校验、Gatekeeper 与 SmartScreen 提示：**
> - 桌面端发布包附带 minisign 更新签名文件（`.sig` + `latest.json`）供应用内更新校验，GitHub Releases 页面也展示了各资产的 SHA-256 摘要（无独立 `SHA256SUMS` 文件）。
> - **macOS**：当前版本暂未使用 Apple Developer 证书公证。若首次打开被 Gatekeeper 拦截，将 `Zippix.app` 移入 `/Applications` 后执行：
>   ```bash
>   xattr -cr /Applications/Zippix.app
>   ```
> - **Windows**：未购买 EV 证书，首次运行可能弹出 SmartScreen 提示；确认下载自 GitHub Releases 后点击「更多信息 → 仍要运行」即可。

> [!IMPORTANT]
> **应用内更新边界：** 签名应用内更新适用于 macOS `/Applications/Zippix.app`、Windows NSIS/MSI 等可写安装路径。直接从只读 DMG 挂载卷运行、无写权限目录、Linux `.deb`/`.rpm` 包管理安装或离线/网络受限环境下无法自动替换，请前往 [GitHub Releases](https://github.com/Jaaayden/zippix/releases/latest) 手动下载更新。

### 快速上手

1. **导入图片**：拖入图片或多级文件夹（macOS 亦支持拖到程序坞图标或通过右键「打开方式」导入）。
2. **调整参数**：在底部控制栏选择目标格式、压缩强度（`0`–`10`）、目标大小、缩放尺寸与输出方式；参数会自动持久化（为防误操作，重启后「覆盖原文件」会自动回退为「原文件夹」）。
3. **前后对比**：点击任一已完成行的眼睛图标，拖动分割线并以 `适应` / `100%` / `200%` 缩放检视画质。
4. **个性化设置**：在「设置」中切换界面语言（**English** / **简体中文**）、外观主题、并发线程、EXIF / ICC 保留及更新偏好。

#### CLI 常用示例

以下为在本机 Apple M1 Max 上使用本文截图同款 5 张合成演示样张的真实输出：

```console
$ zippix ./demo -o ./out -s 2 --lang zh
[最优] tiny-badge.png -> tiny-badge-zippix.png | 293 B -> 293 B (-0.0%) | 48x48 | 6 ms
[完成] architecture-diagram.svg -> architecture-diagram-zippix.svg | 41.2 KB -> 37.3 KB (-9.4%) | 1200x720 | 10 ms
[完成] ui-dashboard.png -> ui-dashboard-zippix.png | 2.06 MB -> 502.6 KB (-76.2%) | 1600x1000 | 203 ms
[完成] product-hero.webp -> product-hero-zippix.webp | 580.1 KB -> 282.8 KB (-51.2%) | 1600x1000 | 212 ms
[完成] alpine-sunset.jpg -> alpine-sunset-zippix.jpg | 785.0 KB -> 190.0 KB (-75.8%) | 1920x1080 | 276 ms

总计：完成 4 / 最优 1 / 失败 0 | 3.44 MB -> 1013.0 KB（节省 71.2%）| 耗时 0.28 s
```

```bash
# 递归压缩为 WebP（强度 2），并在输出目录保留原文件夹层级
zippix ./demo -o ./out -s 2 -f webp

# 目标不超过 200 KB，并回写 EXIF（方向自动归一化为 1）
zippix ./photos --target-kb 200 --preserve-exif

# 输出结构化 JSON（便于脚本/Agent 调用）
zippix ./photos/alpine-sunset.jpg --target-kb 200 --json
```

<details>
<summary>快捷键一览</summary>

| 快捷键 | 作用域 | 操作 |
| :--- | :--- | :--- |
| <kbd>⌘O</kbd> / <kbd>Ctrl+O</kbd> | 主界面 | 添加图片 |
| <kbd>⇧⌘O</kbd> / <kbd>Ctrl+Shift+O</kbd> | 主界面（桌面端） | 添加文件夹 |
| <kbd>⌘,</kbd> / <kbd>Ctrl+,</kbd> | 主界面 | 打开设置 |
| <kbd>0</kbd> / <kbd>1</kbd> / <kbd>2</kbd> | 对比弹窗 | 缩放到 `适应` / `100%` / `200%` |
| <kbd>+</kbd> / <kbd>-</kbd> | 对比弹窗 | 放大 / 缩小 25% |
| 双击画面 | 对比弹窗 | 切换 `适应` / `100%` |
| 滚轮 | 对比弹窗 | 平滑缩放 |
| <kbd>Esc</kbd> | 弹窗 | 关闭当前弹窗 |

</details>

---

## 隐私、安全与数据透明度

- **数据落盘位置**：所有图片解码、缩放与编码均在本地完成。缩略图仅驻留进程内存；「覆盖原文件」模式在系统临时目录保留会话原图备份，清空列表或关闭应用时自动清理。本地配置文件路径：
  - macOS：`~/Library/Application Support/io.github.jaaayden.zippix/settings.json`
  - Windows：`%APPDATA%\io.github.jaaayden.zippix\settings.json`
  - Linux：`~/.config/io.github.jaaayden.zippix/settings.json`
  - 网页版 PWA：浏览器 `localStorage`（`zippix_web_settings_v1`）
- **凭据与元数据**：无需账号、登录或 API Key。**默认剥离 EXIF 元数据**（拍摄参数与 GPS 位置）；开启保留 EXIF 时自动将方向归 `1` 防二次旋转。ICC 色彩配置默认保留。
- **联网范围与遥测**：零图片上传、零广告、零埋点。桌面端 WebView 强制 `connect-src 'none'`；唯一可选联网请求是 Rust 侧 `tauri-plugin-updater` 向 GitHub Releases 拉取静态 `latest.json`（不发送任何用户数据，可在设置中关闭）。网页版 PWA 离线缓存后可完全断网使用。

---

## 文档与常见问题

- [AI Agent 安装剧本（`docs/agent-setup.md`）](./docs/agent-setup.md) — 自动检测环境、安装、处理 Gatekeeper 与无损验证步骤。
- [GitHub Releases](https://github.com/Jaaayden/zippix/releases) — 安装包、独立 CLI 归档、更新清单与 SHA-256 摘要。
- [在线网页版 PWA](https://jaaayden.github.io/zippix/) — 浏览器本地运行，支持离线缓存。

### 常见问题与排错

<details>
<summary>展开排错对照表</summary>

| 现象 | 平台 | 方案 |
| :--- | :--- | :--- |
| 提示「已损坏，无法打开」或无法验证开发者 | macOS | 将 `Zippix.app` 拖入 `/Applications` 后执行 `xattr -cr /Applications/Zippix.app`。 |
| 找不到 Intel Mac（`x86_64`）安装包 | macOS | 已停止发布 Intel 桌面端预编译包，请使用 [在线网页版](https://jaaayden.github.io/zippix/) 或从源码构建。 |
| 首次运行弹出 SmartScreen 警告 | Windows | 确认下载自 GitHub Releases 后点击「更多信息 → 仍要运行」（未购买 EV 证书）。 |
| AppImage 无法启动 | Linux | 执行 `chmod +x Zippix_*.AppImage`；安装 FUSE2（`libfuse2t64`/`libfuse2`），或附加 `--appimage-extract-and-run` 运行。 |
| 窗口空白或缺少 WebKit 依赖库 | Linux | 优先安装 `.deb` / `.rpm`（通过 `apt` / `dnf` 自动补齐系统 WebKitGTK 依赖）。 |
| 无法选择输出为 HEIC 格式 | Windows / Linux / 网页版 | 原生 HEIC 编码依赖 Apple ImageIO（仅 macOS 支持），其他平台请选择 WebP、AVIF、JPG 或 PNG。 |
| 任务显示「已是最优」而非节省百分比 | 全平台 | 防负优化保护已保留原图，因为重编码后体积并未减小。 |
| 应用内更新失败或无法替换应用 | 桌面端 | 检查到 `github.com` 的网络连接、确认安装路径可写，或前往 [Releases](https://github.com/Jaaayden/zippix/releases/latest) 手动下载覆盖。 |

</details>

---

## 开发构建与参与贡献

<details>
<summary>从源码构建（开发者）</summary>

前置依赖：Rust（stable）、Node.js 22+、`pnpm` 及 `wasm-pack`（构建网页版需 `wasm32-unknown-unknown` target）。Linux / Windows 构建桌面端或 CLI 时如需启用 HEIC 解码，请附加 `--features heic-libheif`（需提前安装系统 `libheif` 与 `nasm`）。

```bash
pnpm install
cargo test --workspace --exclude zippix-wasm
cargo run --release -p zippix-cli -- ./photos -s 2 -f webp
pnpm tauri dev
pnpm tauri:build:unsigned   # 本地无更新签名私钥时调试构建
pnpm build:wasm && pnpm build:web
```

</details>

### 参与贡献

本项目由个人独立维护，非常欢迎你的反馈与参与：

- 遇到 Bug 或有功能建议？欢迎提交 [GitHub Issue](https://github.com/Jaaayden/zippix/issues)（附上可复现样张会更容易定位）。
- 也欢迎提交 Pull Request（较大改动建议先开 Issue 沟通方向）。
- 提交前请本地通过与 CI 一致的校验命令：
  ```bash
  cargo test --workspace --exclude zippix-wasm
  cargo clippy --workspace --exclude zippix-wasm --all-targets -- -D warnings
  pnpm typecheck
  ```

---

## 致谢

- **设计启发**：[图压（TuYa）](https://tuya.xinxiao.tech/) — Zippix 简洁的单窗口拖放流程、压缩强度/目标大小控制栏以及克制直观的交互体验均直接借鉴自图压。
- **框架与前端**：[Tauri v2](https://tauri.app/)、[React](https://react.dev/)、[Vite](https://vite.dev/)、[Tailwind CSS](https://tailwindcss.com/)。
- **编解码与核心引擎**：`mozjpeg-rs`、`zune-jpeg`、`imagequant`、`oxipng`、`libwebp` / `@jsquash/webp`、`ravif`、`avif-decode`、`libheif` / `libheif-js`、`fast_image_resize`、`resvg`、`kamadak-exif`、`rayon`、`fflate`。
- **图标素材**：[Lucide](https://lucide.dev/)（`lucide-react`，ISC License）；应用图标由本项目原生绘制（[`design/AppIcon.swift`](./design/AppIcon.swift)）。

---

## 开源协议

基于 [GPL-3.0-or-later](./LICENSE) 协议开源。

你可以自由地将 Zippix 用于个人或商业用途、修改及再分发；若分发修改版或衍生作品，须以兼容的 GPL-3.0-or-later 协议开放对应源码。仓库内全部 crate（`zippix-core`、`zippix-cli`、`zippix-wasm`、`zippix-desktop`）均采用同一协议。
