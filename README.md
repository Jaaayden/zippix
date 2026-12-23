# Zippix（疾压）

开源、高性能、体积小巧、纯本地的批量图片压缩与格式转换工具，支持 **macOS / Windows / Linux 桌面端**、**纯浏览器本地网页端（PWA）** 以及 **命令行 CLI**。

- 协议：`GPL-3.0-or-later`
- 隐私：图片处理 100% 纯本地运行，零图片上传、零广告、零埋点（桌面端 WebView CSP 已禁用外网请求 `connect-src 'none'`；可选的 GitHub Releases 版本更新检查仅通过 Rust 更新插件发起，可在设置中关闭）
- 在线网页版：<https://jaaayden.github.io/zippix/>

## 核心特性

- **极速引擎**：Rust 原生多核并行调度（`rayon`）+ SIMD 缩放（`fast_image_resize`），桌面端零拷贝传路径。
- **小巧体积**：Tauri v2 复用系统原生 WebView（WKWebView / WebView2 / WebKitGTK），不打包 Chromium。
- **全格式支持**：`JPG / PNG / GIF / SVG / WebP / AVIF / HEIC`
  - **JPG**：`zune-jpeg` 解码 + `mozjpeg-rs`（Progressive + Trellis）编码
  - **PNG**：`imagequant` v4（`pngquant` 纯 Rust 量化）+ `oxipng` 无损压榨
  - **WebP**：桌面端 `libwebp` 原生编解码（强度 0 真无损）；网页端纯 Rust 无损 + 按需懒加载 `@jsquash/webp`
  - **AVIF**：纯 Rust `avif-decode`（`rav1d`）+ `ravif`（`rav1e`）
  - **GIF**：完整保留动图帧与循环次数，支持缩放与调色板量化
  - **SVG**：纯 Rust 矢量精简压缩，转位图时由 `resvg` 高清栅格化
  - **HEIC**：macOS 直接调用系统 **ImageIO / CoreGraphics**（零额外体积、硬件加速读写）；Linux/Windows 可启用 `heic-libheif`（方案 A：开箱解码 HEIC）；网页端按需懒加载 `libheif-js` 解码
- **交互复刻**：
  - 底部配好参数 → 拖入图片/文件夹即开始压缩
  - **压缩强度 0–10**：`0` = 只转格式不压缩（尽量无损），默认 `2`
  - **文件大小模式**：指定 KB/MB 目标，自动二分逼近最高画质
  - **尺寸调整**：宽度/高度留空自动，支持保持原始宽高比、`拉伸`、`裁剪`
  - **安全保存**：原文件夹 / 覆盖原文件（原子替换 + 会话内备份防二次叠压）/ 自定义文件夹，默认输出后缀 `-zippix`
  - **防负优化**：保持原格式且未改尺寸时，体积未变小则自动标记「已是最优」
  - **应用内更新**：桌面端内置版本显示、手动检查更新、启动自动检查/静默下载开关、更新日志与进度条弹窗及跳过版本，签名安装包通过 GitHub Releases 分发
  - **前后对比预览**、**深色 / 浅色 / 跟随系统**主题

## 目录结构

```text
zippix/
├── crates/
│   ├── core/       # 独立 Rust 核心压缩引擎（Native / WASM 共用）
│   ├── cli/        # 命令行批量压图工具 `zippix`
│   └── wasm/       # WebAssembly 封装（无 SharedArrayBuffer 依赖，兼容 GitHub Pages）
├── src-tauri/      # Tauri v2 桌面端外壳与系统能力桥接
├── src/            # 桌面端 & 网页端共用 React + Tailwind 前端与 Web Worker 池
└── .github/workflows/
    ├── ci.yml      # 自动测试、Clippy、TS 类型检查与 Web 构建验证
    ├── pages.yml   # 推送 main 自动构建并部署 GitHub Pages
    └── release.yml # 推送 v* Tag 自动构建 macOS / Windows / Linux 安装包
```

## 本地开发

### 前置依赖
- Rust（stable）+ `wasm32-unknown-unknown` target + `wasm-pack`
- Node.js + pnpm

### 常用命令

```bash
# 安装前端依赖
pnpm install

# 运行核心引擎测试
cargo test --workspace --exclude zippix-wasm

# 编译并运行 CLI
cargo run --release -p zippix-cli -- ./photos -s 2 -f webp

# 启动桌面端开发模式
pnpm tauri dev

# 构建桌面端安装包（需配置 TAURI_SIGNING_PRIVATE_KEY 生成签名更新包）
pnpm tauri build

# 本地无签名密钥构建桌面端安装包（供贡献者本地调试）
pnpm tauri:build:unsigned

# 构建网页端 WASM + 静态站点（输出至 dist-web/）
pnpm build:wasm && pnpm build:web
pnpm dev:web
```

## 部署网页端（GitHub Pages）

推送代码到 GitHub 后，在仓库 `Settings → Pages → Source` 选择 **GitHub Actions**，每次推送 `main` 即会自动编译 `crates/wasm` 并部署纯静态网页端，无需任何 COOP/COEP 响应头配置。
