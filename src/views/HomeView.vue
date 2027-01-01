<script setup lang="ts">
import { computed, ref } from "vue";
import { useAccountsStore } from "../stores/accounts";
import AccountRow from "../components/AccountRow.vue";
import AddAccountModal from "../components/AddAccountModal.vue";

const store = useAccountsStore();
const showAdd = ref(false);
const error = ref("");

/** 停止后 total 保持不变，用完成数对比可以看出是不是中途停的 */
const summaryTitle = computed(() =>
  store.done < store.total ? `已停止（完成 ${store.done}/${store.total}）` : "签到完成",
);

const summaryCounts = computed(() => {
  const results = store.summary ?? [];
  const count = (status: string) => results.filter(r => r.status === status).length;
  return { success: count("success"), already: count("already"), failed: count("failed") };
});

/** 批量时说明正在处理哪个账号，避免只知道进度不知道对象 */
const activeRemark = computed(() => store.accounts.find(a => a.id === store.activeId)?.remark ?? "");

async function checkinAll() {
  error.value = "";
  try {
    await store.checkinAll();
  } catch (e) {
    error.value = String(e);
  }
}
</script>

<template>
  <section class="home">
    <div class="toolbar">
      <button class="primary" :disabled="store.loading" @click="checkinAll">
        {{ store.loading ? "签到中…" : "一键签到" }}
      </button>
      <button v-if="store.loading" @click="store.stopCheckinAll()">停止</button>
      <button v-else @click="showAdd = true">添加账号</button>
      <span v-if="store.loading" class="batch-progress">
        {{ store.done }}/{{ store.total }}<template v-if="activeRemark"> · 正在处理 {{ activeRemark }}</template>
      </span>
    </div>
    <p v-if="error" class="error">{{ error }}</p>
    <div v-if="store.summary && !store.loading" class="batch-summary">
      <span class="batch-counts">
        {{ summaryTitle }}：成功 {{ summaryCounts.success }} · 已签 {{ summaryCounts.already }} ·
        失败 <span :class="{ failed: summaryCounts.failed > 0 }">{{ summaryCounts.failed }}</span>
      </span>
      <button class="batch-close" @click="store.dismissSummary()">知道了</button>
    </div>
    <ul class="account-list">
      <AccountRow v-for="a in store.accounts" :key="a.id" :account="a" />
    </ul>
    <p v-if="!store.accounts.length" class="empty">还没有账号，点击“添加账号”开始。</p>
    <AddAccountModal v-if="showAdd" @close="showAdd = false" />
  </section>
</template>
