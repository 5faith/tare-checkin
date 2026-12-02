<script setup lang="ts">
import { ref } from "vue";
import { useAccountsStore } from "../stores/accounts";
import AccountRow from "../components/AccountRow.vue";
import AddAccountModal from "../components/AddAccountModal.vue";

const store = useAccountsStore();
const showAdd = ref(false);
const error = ref("");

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
      <button @click="showAdd = true">添加账号</button>
    </div>
    <p v-if="error" class="error">{{ error }}</p>
    <ul class="account-list">
      <AccountRow v-for="a in store.accounts" :key="a.id" :account="a" />
    </ul>
    <p v-if="!store.accounts.length" class="empty">还没有账号，点击“添加账号”开始。</p>
    <AddAccountModal v-if="showAdd" @close="showAdd = false" />
  </section>
</template>
