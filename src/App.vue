<script setup lang="ts">
import { computed, ref, onMounted } from "vue";
import TitleBar from "./components/TitleBar.vue";
import HomeView from "./views/HomeView.vue";
import HistoryView from "./views/HistoryView.vue";
import SettingsView from "./views/SettingsView.vue";
import { useAccountsStore } from "./stores/accounts";

type Tab = "home" | "history" | "settings";
const tab = ref<Tab>("home");
const store = useAccountsStore();

const TABS: { value: Tab; label: string; view: typeof HomeView }[] = [
  { value: "home", label: "账号", view: HomeView },
  { value: "history", label: "历史", view: HistoryView },
  { value: "settings", label: "设置", view: SettingsView },
];

// KeepAlive 保活三个视图：历史页的筛选与设置页未保存的编辑不会因切标签被清空
const currentView = computed(() => TABS.find(t => t.value === tab.value)!.view);

onMounted(() => store.load());
</script>

<template>
  <div class="app-shell">
    <TitleBar />
    <nav class="tabs" role="tablist" aria-label="主导航">
      <button
        v-for="t in TABS"
        :key="t.value"
        role="tab"
        :aria-selected="tab === t.value"
        :class="{ active: tab === t.value }"
        @click="tab = t.value"
      >
        {{ t.label }}
      </button>
    </nav>
    <main class="content">
      <KeepAlive>
        <component :is="currentView" role="tabpanel" :aria-label="TABS.find(t => t.value === tab)!.label" />
      </KeepAlive>
    </main>
  </div>
</template>
