<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

const win = getCurrentWindow();
const minimize = () => win.minimize();

// 「关闭 = 隐藏到托盘」是反直觉行为，首次关闭时给一次系统气泡说明
const HINT_KEY = "tray-hint-shown";

async function hide() {
  if (!localStorage.getItem(HINT_KEY)) {
    localStorage.setItem(HINT_KEY, "1");
    try {
      await invoke("notify_tray_hint");
    } catch (e) {
      console.warn("[titlebar] 托盘提示发送失败", e);
    }
  }
  await win.hide();
}
</script>

<template>
  <header class="titlebar" data-tauri-drag-region>
    <div class="traffic">
      <button class="dot min" title="最小化" aria-label="最小化" @click="minimize">
        <svg viewBox="0 0 12 12"><path d="M3 6h6" /></svg>
      </button>
      <button class="dot close" title="关闭到托盘，签到仍在后台进行" aria-label="关闭到托盘" @click="hide">
        <svg viewBox="0 0 12 12"><path d="M3 3l6 6M9 3l-6 6" /></svg>
      </button>
    </div>
    <span class="title" data-tauri-drag-region>Trae 签到</span>
  </header>
</template>
