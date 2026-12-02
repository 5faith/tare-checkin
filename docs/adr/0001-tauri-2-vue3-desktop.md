# 桌面技术栈选用 Tauri 2 + Vue 3

本项目是 Windows 自用的 Trae 多账号签到小工具。我们选择 Tauri 2 + Vue 3 + TypeScript，而不是改造 TraeTools（.NET 9 / Avalonia）、Electron 或 C# WPF/WinUI。理由：安装包和内存占用最小，符合“小且简洁”；可复用现有 `toolkit-desktop` 的工程约定；同类项目 TraeWorkAssistant 已验证 Tauri 2 可行。代价是读取 WebView2 Cookie、DPAPI 加密等 Windows 能力需要用 Rust 原生扩展实现。

## Considered Options

- **Fork TraeTools（.NET 9 / Avalonia）**：逆向逻辑现成，但仓库已停止维护、GPL-3.0 传染、需要 .NET 桌面运行时，且 UI 技术栈不同。
- **Electron + Vue**：Cookie 访问最简单，但安装包与内存显著更大。
- **C# WPF/WinUI**：WebView2 集成最顺，但需要新学一套技术栈，且不符合体积目标。
