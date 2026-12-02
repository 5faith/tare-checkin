<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";
const win = getCurrentWindow();
const minimize = () => win.minimize();
const hide = () => win.hide();
</script>

<template>
  <header class="titlebar" data-tauri-drag-region>
    <span class="title">Trae 签到</span>
    <div class="actions">
      <button title="最小化" @click="minimize">—</button>
      <button title="关闭到托盘" @click="hide">×</button>
    </div>
  </header>
</template>
