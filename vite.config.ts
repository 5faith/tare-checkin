import { defineConfig } from "vite";
import { readFileSync } from "node:fs";
import vue from "@vitejs/plugin-vue";

const pkg = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf-8")) as { version: string };

export default defineConfig({
  plugins: [vue()],
  // 版本号只在 package.json 里维护，构建期注入界面，避免两处数字漂移
  define: { __APP_VERSION__: JSON.stringify(pkg.version) },
  clearScreen: false,
  server: {
    // 1420 落在 Windows Hyper-V/WSL 预留的排除端口段（1385-1484），监听会 EACCES
    port: 29999,
    strictPort: true,
    // 便携模式下 WebView2 数据目录位于 src-tauri/target，Vite 监听被锁文件会 EBUSY 崩溃
    watch: { ignored: ["**/src-tauri/**"] },
  },
  test: {
    environment: "jsdom",
    globals: true,
  },
});
