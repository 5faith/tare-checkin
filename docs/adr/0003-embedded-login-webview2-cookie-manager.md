# 内嵌登录并通过 WebView2 原生接口读取 Cookie

登录采用应用内的 WebView 窗口：登录成功后，通过 Tauri 的 `with_webview` / `PlatformWebview::controller()` 调用 WebView2 CookieManager，读取 HttpOnly 的 `X-Cloudide-Session`，并从 localStorage 读取 Cloud-IDE JWT；同时提供从本机 Trae 客户端 `storage.json` 导入当前账号作为零登录兜底。选择该方案而不是 TWA 的系统浏览器 OAuth（需要 PKCE、ECDSA 设备证明与 refresh 轮换），是为了保留内嵌体验并复用更简单的“会话换 8 小时 JWT”模型。代价是依赖 Windows 专属的 WebView2 COM 接口和 `webview2-com` crate。

## Considered Options

- **内嵌 WebView 拦截 OAuth 回调**：不依赖 Cookie，但需要实现 PKCE、ECDSA P-256 设备证明与 refresh 轮换，复杂度明显更高。
- **系统浏览器 OAuth + 本地回调**：Tauri 下已验证，但失去内嵌体验，多账号需要反复切换浏览器登录态。
- **换 Electron / C#**：Cookie API 更直接，但违背体积与技术栈目标。
