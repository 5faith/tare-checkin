<script setup lang="ts">
import { onMounted, ref } from "vue";
import type { AccountView, CreditPack } from "../types";
import { api } from "../api";
import { useDialog } from "../composables/useDialog";

const props = defineProps<{ account: AccountView }>();
const emit = defineEmits<{ close: [] }>();
const packs = ref<CreditPack[]>([]);
const loading = ref(true);
const error = ref("");

const open = ref(true);
const panel = ref<HTMLElement | null>(null);
const { onKeydown } = useDialog(open, panel, () => emit("close"));

onMounted(async () => {
  try {
    const list = await api.getCreditsHistory(props.account.id);
    // 按到期时间倒序，与 Trae 网页“历史积分明细”的展示顺序一致
    packs.value = list.sort((a, b) => b.expire_time - a.expire_time);
  } catch (e) {
    error.value = String(e);
  } finally {
    loading.value = false;
  }
});

function formatTime(ts: number) {
  const d = new Date(ts * 1000);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}/${p(d.getMonth() + 1)}/${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
}

function expired(ts: number) {
  return ts > 0 && ts * 1000 < Date.now();
}

function fmt(n: number) {
  return Number.isInteger(n) ? String(n) : n.toFixed(2);
}

function remaining(pack: CreditPack) {
  return Math.max(pack.total - pack.used, 0);
}
</script>

<template>
  <div class="modal-mask" @click.self="emit('close')" @keydown="onKeydown">
    <div ref="panel" class="modal history-modal" role="dialog" aria-modal="true" aria-labelledby="credits-modal-title" tabindex="-1">
      <h2 id="credits-modal-title">历史积分明细</h2>
      <p class="hint">{{ account.remark }} · 积分记录</p>
      <div v-if="loading" class="hint">加载中…</div>
      <div v-else-if="error" class="error">{{ error }}</div>
      <ul v-else class="history-list">
        <li v-for="(pack, i) in packs" :key="i">
          <div class="history-main">
            <strong>{{ pack.title }}</strong>
            <small>
              {{ formatTime(pack.expire_time) }}
              <span v-if="expired(pack.expire_time)" class="expired">过期</span>
            </small>
          </div>
          <span class="history-amount">{{ fmt(remaining(pack)) }}/{{ fmt(pack.total) }}</span>
        </li>
        <li v-if="!packs.length" class="hint">暂无积分记录</li>
      </ul>
      <div class="modal-actions">
        <button @click="emit('close')">关闭</button>
      </div>
    </div>
  </div>
</template>
