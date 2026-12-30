<script setup lang="ts">
import { onMounted, ref } from "vue";
import { api } from "../api";

const maxAccounts = ref(3);
const saved = ref("");

const scheduleEnabled = ref(true);
const scheduleTime = ref("09:00");
const autoStart = ref(true);
const scheduleSaved = ref("");
const scheduleError = ref("");

onMounted(async () => {
  maxAccounts.value = await api.getMaxAccounts();
  try {
    const cfg = await api.getSchedule();
    scheduleEnabled.value = cfg.enabled;
    scheduleTime.value = cfg.time;
    autoStart.value = cfg.auto_start;
  } catch (e) {
    scheduleError.value = String(e);
  }
});

async function save() {
  await api.setMaxAccounts(maxAccounts.value);
  saved.value = "已保存";
  setTimeout(() => (saved.value = ""), 1500);
}

async function saveSchedule() {
  scheduleError.value = "";
  if (!/^\d{2}:\d{2}$/.test(scheduleTime.value)) {
    scheduleError.value = "时间格式应为 HH:MM";
    return;
  }
  try {
    await api.setSchedule(scheduleEnabled.value, scheduleTime.value);
    await api.setAutoStart(autoStart.value);
    scheduleSaved.value = "已保存";
    setTimeout(() => (scheduleSaved.value = ""), 1500);
  } catch (e) {
    scheduleError.value = String(e);
  }
}
</script>

<template>
  <section class="settings">
    <h2>设置</h2>
    <label>账号上限（1–10）<input v-model.number="maxAccounts" type="number" min="1" max="10" /></label>
    <p class="hint">超过 3 个账号会显著增加风控风险，请谨慎调整。</p>
    <div class="save-row">
      <button class="primary" @click="save">保存</button>
      <span v-if="saved">{{ saved }}</span>
    </div>
    <hr />

    <h3>定时签到</h3>
    <label class="check-row"><input v-model="scheduleEnabled" type="checkbox" /> 启用每日定时签到</label>
    <label>签到时间（本地时间）<input v-model="scheduleTime" type="time" /></label>
    <label class="check-row"><input v-model="autoStart" type="checkbox" /> 开机自动启动（静默到托盘）</label>
    <p class="hint">
      到点后自动为所有启用账号签到；错过时间会在启动或唤醒后补签。失败最多重试 2 次，间隔 30 分钟。
      应用需保持运行，关闭窗口只会隐藏到托盘。
    </p>
    <div class="save-row">
      <button class="primary" @click="saveSchedule">保存定时设置</button>
      <span v-if="scheduleSaved">{{ scheduleSaved }}</span>
      <span v-if="scheduleError" class="error">{{ scheduleError }}</span>
    </div>
    <hr />
    <p>版本 0.1.0 · 支持 Trae CN 与 WorkBuddy · 数据保存在 exe 同目录</p>
  </section>
</template>
