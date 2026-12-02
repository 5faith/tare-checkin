<script setup lang="ts">
import { ref, onMounted } from "vue";
import TitleBar from "./components/TitleBar.vue";
import HomeView from "./views/HomeView.vue";
import HistoryView from "./views/HistoryView.vue";
import SettingsView from "./views/SettingsView.vue";
import { useAccountsStore } from "./stores/accounts";

type Tab = "home" | "history" | "settings";
const tab = ref<Tab>("home");
const store = useAccountsStore();

onMounted(() => store.load());
</script>

<template>
  <div class="app-shell">
    <TitleBar />
    <nav class="tabs">
      <button :class="{ active: tab === 'home' }" @click="tab = 'home'">账号</button>
      <button :class="{ active: tab === 'history' }" @click="tab = 'history'">历史</button>
      <button :class="{ active: tab === 'settings' }" @click="tab = 'settings'">设置</button>
    </nav>
    <main class="content">
      <HomeView v-if="tab === 'home'" />
      <HistoryView v-else-if="tab === 'history'" />
      <SettingsView v-else />
    </main>
  </div>
</template>
