<script setup lang="ts">
import { onMounted, ref } from "vue";
import { api } from "../api";

const maxAccounts = ref(3);
const saved = ref("");

onMounted(async () => { maxAccounts.value = await api.getMaxAccounts(); });

async function save() {
  await api.setMaxAccounts(maxAccounts.value);
  saved.value = "已保存";
  setTimeout(() => (saved.value = ""), 1500);
}
</script>

<template>
  <section class="settings">
    <h2>设置</h2>
    <label>账号上限（1–10）<input v-model.number="maxAccounts" type="number" min="1" max="10" /></label>
    <p class="hint">超过 3 个账号会显著增加风控风险，请谨慎调整。</p>
    <button class="primary" @click="save">保存</button>
    <p v-if="saved">{{ saved }}</p>
    <hr />
    <p>版本 0.1.0 · 仅支持 Trae CN · 数据保存在 exe 同目录</p>
  </section>
</template>
