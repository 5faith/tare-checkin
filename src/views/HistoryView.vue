<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useAccountsStore } from "../stores/accounts";
import { api } from "../api";
import type { RecordView } from "../types";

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

async function load() {
  if (!selected.value) return;
  const list = await api.getHistory(selected.value, month.value);
  // “今日已签”同样是有效签到记录，需要保留，否则外部客户端已签到时会显示为空
  records.value = list;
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

function statusText(status: string) {
  if (status === "success") return "成功";
  if (status === "already") return "已签到";
  if (status === "failed") return "失败";
  return status;
}
const streak = computed(() => {
  let count = 0;
  const set = new Set(records.value.filter(r => r.status === "success" || r.status === "already").map(r => r.date));
  const day = new Date();
  while (set.has(localDate(day))) {
    count++;
    day.setDate(day.getDate() - 1);
  }
  return count;
});
</script>

<template>
  <section class="history">
    <div class="toolbar">
      <select v-model="selected" @change="load">
        <option v-for="a in store.accounts" :key="a.id" :value="a.id">{{ a.remark }}</option>
      </select>
      <input v-model="month" type="month" @change="load" />
    </div>
    <p>连续签到：{{ streak }} 天</p>
    <ul class="record-list">
      <li v-for="r in records" :key="r.date">
        <span>{{ r.date }}</span>
        <span>{{ statusText(r.status) }}</span>
        <span class="source">{{ r.source === "scheduled" ? "定时" : "手动" }}</span>
        <span class="credits">{{ r.credits }}</span>
      </li>
    </ul>
  </section>
</template>
