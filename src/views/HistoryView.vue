<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useAccountsStore } from "../stores/accounts";
import { api } from "../api";
import type { RecordView } from "../types";

const store = useAccountsStore();
const selected = ref(store.accounts[0]?.id ?? "");
const month = ref(new Date().toISOString().slice(0, 7));
const records = ref<RecordView[]>([]);

async function load() {
  if (!selected.value) return;
  const list = await api.getHistory(selected.value, month.value);
  // 只展示实际发起的签到记录；“已签到”只用于今日状态，不进入历史
  records.value = list.filter(r => r.status !== "already");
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
  if (status === "failed") return "失败";
  return status;
}
const streak = computed(() => {
  let count = 0;
  const set = new Set(records.value.filter(r => r.status === "success" || r.status === "already").map(r => r.date));
  const day = new Date();
  while (set.has(day.toISOString().slice(0, 10))) {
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
        <span>{{ r.credits }}</span>
      </li>
    </ul>
  </section>
</template>
