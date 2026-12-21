# Linux 中文输入法与图形后端说明（egui 0.38.1）

## 本次升级

- `eframe`、`egui`、`egui_extras` 统一固定为 `0.38.1`。
- 迁移 `eframe::App`：将原 `update` 拆分为 `logic` 和 `ui`。
- 将旧版 `TopBottomPanel` / `SidePanel` 迁移到 0.38 的 `Panel`，所有主面板在根 `Ui` 中构建。
- 更新字体数据 `Arc<FontData>` API。
- 更新 `Frame::NONE` 和 `corner_radius` API。
- 使用 eframe 0.38.1 默认 WGPU 渲染器，不启用 Glow 后端。这样可避免应用选择旧 Glow/Glutin/EGL 渲染路径；实际设备仍需具备可用的 WGPU/Vulkan 驱动。

## 重要环境要求

eframe 0.38.1 的最低 Rust 版本为 **1.95.0**，依赖使用 Rust 2024 edition。请先确认：

```bash
rustc --version
cargo --version
```

如果 Rust 版本低于 1.95.0，请先升级 Rust 工具链：

```bash
rustup update stable
rustup default stable
```

## 构建

```bash
cargo generate-lockfile
cargo build --release
```

正常启动直接运行：

```bash
./target/release/rust_cal
```

不需要运行 `scripts/run-linux-ime.sh`。该脚本仅保留作诊断用途。

## Fcitx5 / Wayland 前提

- Wayland 原生输入依赖桌面合成器与 Fcitx5 提供兼容的 Wayland text-input 协议。
- X11/XWayland 输入依赖 XIM 环境配置；请确认 `XMODIFIERS` 与 Fcitx5 XIM 前端配置正确。
- 不要全局强制设置 GTK/Qt 输入法模块；RustCal 是 winit/egui 原生应用，不是 GTK/Qt 应用。

## 验收项目

在 UOS ARM64 上分别验证 Wayland 和 X11：

1. 单行文本框连续输入中文，至少连续提交 20 组词语。
2. 多行文本框连续输入中文。
3. 预编辑、候选选择、Commit 上屏、退格、方向键、鼠标移动光标。
4. 在不同文本框之间切换焦点，再次输入。
5. 复制粘贴与中文混合输入。
6. 关闭应用后重新启动，确认无需脚本即可运行。

## 说明

源码升级和静态检查不等于在统信 UOS ARM64 桌面完成实测。本项目尚未在用户的 UOS Wayland/X11 + Fcitx5 环境中验证输入法及 WGPU 驱动；如果启动失败，请提供终端日志，以及 `rustc --version`、`vulkaninfo --summary`（如已安装）和 `fcitx5-diagnose` 输出。
