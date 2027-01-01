<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { api } from "../api";

const maxAccounts = ref(3);
const scheduleEnabled = ref(true);
const scheduleTime = ref("09:00");
const autoStart = ref(true);

// 基准值 = 最近一次成功保存时的快照，和当前值不同就说明有未保存修改
const baseline = ref("");
const savedAt = ref("");
const error = ref("");
const saving = ref(false);
const version = __APP_VERSION__;

const snapshot = computed(() =>
  JSON.stringify({
    maxAccounts: maxAccounts.value,
    scheduleEnabled: scheduleEnabled.value,
    scheduleTime: scheduleTime.value,
    autoStart: autoStart.value,
  }),
);
const dirty = computed(() => baseline.value !== "" && baseline.value !== snapshot.value);

onMounted(async () => {
  maxAccounts.value = await api.getMaxAccounts();
  try {
    const cfg = await api.getSchedule();
    scheduleEnabled.value = cfg.enabled;
    scheduleTime.value = cfg.time;
    autoStart.value = cfg.auto_start;
  } catch (e) {
    error.value = String(e);
  }
  baseline.value = snapshot.value;
});

// 一份配置一个保存入口：避免改了上限却点了另一组的保存按钮
async function save() {
  error.value = "";
  if (!/^\d{2}:\d{2}$/.test(scheduleTime.value)) {
    error.value = "时间格式应为 HH:MM";
    return;
  }
  saving.value = true;
  try {
    await api.setMaxAccounts(maxAccounts.value);
    await api.setSchedule(scheduleEnabled.value, scheduleTime.value);
    await api.setAutoStart(autoStart.value);
    baseline.value = snapshot.value;
    savedAt.value = `已保存 ${new Date().toLocaleTimeString("zh-CN", { hour: "2-digit", minute: "2-digit" })}`;
  } catch (e) {
    error.value = String(e);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <section class="settings">
    <h2>设置</h2>

    <h3>账号</h3>
    <label>账号上限（1–10）<input v-model.number="maxAccounts" type="number" min="1" max="10" /></label>
    <p class="hint">超过 3 个账号会显著增加风控风险，请谨慎调整。</p>

    <h3>定时签到</h3>
    <label class="check-row"><input v-model="scheduleEnabled" type="checkbox" /> 启用每日定时签到</label>
    <label>签到时间（本地时间）<input v-model="scheduleTime" type="time" /></label>
    <label class="check-row"><input v-model="autoStart" type="checkbox" /> 开机自动启动（静默到托盘）</label>
    <p class="hint">
      到点后自动为所有启用账号签到；错过时间会在启动或唤醒后补签。失败最多重试 2 次，间隔 30 分钟。
      应用需保持运行，关闭窗口只会隐藏到托盘。
    </p>

    <div class="save-row">
      <button class="primary" :disabled="saving" @click="save">{{ saving ? "保存中…" : "保存全部" }}</button>
      <span v-if="dirty" class="hint">有未保存的修改</span>
      <span v-else-if="savedAt" class="hint" role="status" aria-live="polite">{{ savedAt }}</span>
      <span v-if="error" class="error">{{ error }}</span>
    </div>
    <hr />
    <p class="hint">版本 {{ version }} · 支持 Trae CN 与 WorkBuddy · 数据保存在 exe 同目录</p>
  </section>
</template>
