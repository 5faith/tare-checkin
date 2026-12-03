import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";

export default defineConfig({
  plugins: [vue()],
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
