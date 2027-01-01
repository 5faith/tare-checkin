<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import { useAccountsStore } from "../stores/accounts";
import { api } from "../api";
import type { AccountView, RecordView } from "../types";

const store = useAccountsStore();
// 记录日期按本地时区生成，月份筛选也必须用本地时间，否则每月 1 号早上会显示上个月
function localMonth(d: Date) {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

function localDate(d: Date) {
  return `${localMonth(d)}-${String(d.getDate()).padStart(2, "0")}`;
}

const selected = ref(store.accounts[0]?.id ?? "");
const month = ref(localMonth(new Date()));
const records = ref<RecordView[]>([]);
const streak = ref(0);
const loading = ref(false);
const error = ref("");

async function load() {
  if (!selected.value) {
    records.value = [];
    streak.value = 0;
    return;
  }
  loading.value = true;
  error.value = "";
  try {
    // 连续天数独立取数，只受账号影响、不受所选月份影响
    const [list, days] = await Promise.all([
      api.getHistory(selected.value, month.value),
      api.getStreak(selected.value),
    ]);
    // “今日已签”同样是有效签到记录，需要保留，否则外部客户端已签到时会显示为空
    records.value = list;
    streak.value = days;
  } catch (e) {
    error.value = String(e);
  } finally {
    loading.value = false;
  }
}

onMounted(load);
watch(
  () => store.accounts.map(a => a.id).join(","),
  () => {
    if (!selected.value && store.accounts.length) {
      selected.value = store.accounts[0].id;
      load();
    }
  },
);

/** 别称不校验唯一，选项补类型与 ID 尾号才区分得开同名账号 */
function accountLabel(a: AccountView) {
  const type = a.account_type === "workbuddy" ? "WorkBuddy" : "Trae";
  return `${a.remark} · ${type} · ${a.id.slice(-4)}`;
}

function statusText(status: string) {
  if (status === "success") return "成功";
  if (status === "already") return "已签到";
  if (status === "failed") return "失败";
  return status;
}
</script>

<template>
  <section class="history">
    <div class="toolbar">
      <select
        v-model="selected"
        aria-label="选择账号"
        :disabled="!store.accounts.length"
        @change="load"
      >
        <option v-for="a in store.accounts" :key="a.id" :value="a.id">{{ accountLabel(a) }}</option>
      </select>
      <input
        v-model="month"
        type="month"
        aria-label="选择月份"
        :disabled="!store.accounts.length"
        @change="load"
      />
    </div>
    <p v-if="!store.accounts.length" class="hint">还没有账号，去「账号」页添加后再查看记录。</p>
    <template v-else>
      <p v-if="streak > 0" class="hint">已连续签到 {{ streak }} 天（截至今天）</p>
      <p v-if="loading" class="hint">加载中…</p>
      <template v-else-if="error">
        <p class="error">{{ error }}</p>
        <button @click="load">重试</button>
      </template>
      <ul v-else-if="records.length" class="record-list">
        <li v-for="r in records" :key="r.date">
          <span>{{ r.date }}</span>
          <span>{{ statusText(r.status) }}</span>
          <span class="source">{{ r.source === "scheduled" ? "定时" : "手动" }}</span>
          <span class="credits">{{ r.credits }}</span>
        </li>
      </ul>
      <p v-else class="hint">本月暂无签到记录。</p>
    </template>
  </section>
</template>
