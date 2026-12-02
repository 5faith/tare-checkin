<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";
const win = getCurrentWindow();
const minimize = () => win.minimize();
const hide = () => win.hide();
</script>

<template>
  <header class="titlebar" data-tauri-drag-region>
    <div class="traffic">
      <button class="dot min" title="最小化" aria-label="最小化" @click="minimize">
        <svg viewBox="0 0 12 12"><path d="M3 6h6" /></svg>
      </button>
      <button class="dot close" title="关闭到托盘" aria-label="关闭到托盘" @click="hide">
        <svg viewBox="0 0 12 12"><path d="M3 3l6 6M9 3l-6 6" /></svg>
      </button>
    </div>
    <span class="title" data-tauri-drag-region>Trae 签到</span>
  </header>
</template>
