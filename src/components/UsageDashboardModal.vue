<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import type { AccountView, UsageRange } from "../types";
import { useUsageStore } from "../stores/usage";

const props = defineProps<{ account: AccountView }>();
const emit = defineEmits<{ close: [] }>();
const store = useUsageStore();

const RANGES: { value: UsageRange; label: string }[] = [
  { value: "today", label: "今日" },
  { value: "7d", label: "7 天" },
  { value: "30d", label: "30 天" },
];

const range = ref<UsageRange>("today");
const cacheKey = computed(() => store.key(props.account.id, range.value));
const data = computed(() => store.cache[cacheKey.value]);
const loading = computed(() => store.loading[cacheKey.value] ?? false);
const error = computed(() => store.errors[cacheKey.value] ?? "");

// 有缓存时先展示旧数据，同时后台刷新；无缓存时才显示加载中
function load(force = false) {
  store.load(props.account.id, range.value, force);
}

onMounted(() => load(!!data.value));
watch(range, () => load(!!data.value));

const maxBucket = computed(() => Math.max(0.001, ...(data.value?.buckets.map(b => b.credits) ?? [])));
const hasTokens = computed(() => {
  const t = data.value?.tokens;
  return !!t && t.input + t.output + t.cache_read + t.cache_write > 0;
});

function fmt(n: number) {
  return Number.isInteger(n) ? String(n) : n.toFixed(2);
}

// 留出柱顶数字的空间，柱子最高只占绘图区的 85%
function barHeight(credits: number) {
  if (credits <= 0) return "0%";
  return `${Math.max((credits / maxBucket.value) * 85, 2)}%`;
}

// 柱顶与 Y 轴使用紧凑数字，避免在窄柱子上溢出
function compact(n: number) {
  if (n >= 1000) return Math.round(n).toString();
  if (n >= 10) return n.toFixed(0);
  return n.toFixed(1);
}
</script>

<template>
  <div class="modal-mask" @click.self="emit('close')">
    <div class="modal usage-modal">
      <h2>用量看板</h2>
      <p class="hint">{{ account.remark }} · 额度消耗</p>

      <div class="usage-tabs">
        <button
          v-for="r in RANGES"
          :key="r.value"
          :class="{ active: range === r.value }"
          @click="range = r.value"
        >
          {{ r.label }}
        </button>
      </div>

      <p v-if="error" class="error">{{ error }}</p>
      <div v-if="!data && loading" class="hint">加载中…</div>

      <template v-if="data">
        <div class="usage-summary">
          <div class="usage-stat">
            <strong>{{ fmt(data.total_credits) }}</strong>
            <span>消耗积分</span>
          </div>
          <div class="usage-stat">
            <strong>{{ data.session_count }}</strong>
            <span>用量记录</span>
          </div>
          <div v-if="data.avg_daily_credits !== null" class="usage-stat">
            <strong>{{ fmt(data.avg_daily_credits) }}</strong>
            <span>日均消耗</span>
          </div>
        </div>

        <p v-if="hasTokens" class="hint usage-tokens">
          Token：输入 {{ data.tokens.input }} · 输出 {{ data.tokens.output }} · 缓存读
          {{ data.tokens.cache_read }} · 缓存写 {{ data.tokens.cache_write }}
        </p>

        <div class="usage-chart">
          <div class="usage-yaxis">
            <span>{{ compact(maxBucket) }}</span>
            <span>{{ compact(maxBucket / 2) }}</span>
            <span>0</span>
          </div>
          <div class="usage-plot">
            <div class="usage-plot-inner">
              <div class="usage-grid" aria-hidden="true"><i></i><i></i><i></i></div>
              <div class="usage-bars" :class="{ compact: range === 'today' }">
                <div
                  v-for="b in data.buckets"
                  :key="b.label"
                  class="usage-slot"
                  :title="`${b.label}：${fmt(b.credits)} 积分 · ${b.sessions} 条`"
                >
                  <div class="usage-bar-area">
                    <span v-if="b.credits > 0" class="usage-value">{{ compact(b.credits) }}</span>
                    <div class="usage-bar-fill" :style="{ height: barHeight(b.credits) }"></div>
                  </div>
                  <span class="usage-bar-label">{{ b.label }}</span>
                </div>
              </div>
            </div>
          </div>
        </div>

        <div class="usage-models">
          <h3>模型占比</h3>
          <ul>
            <li v-for="m in data.models" :key="m.name">
              <span>{{ m.name }}</span>
              <span>{{ fmt(m.credits) }} 积分 · {{ m.sessions }} 条</span>
            </li>
            <li v-if="!data.models.length" class="hint">该区间暂无用量</li>
          </ul>
        </div>
      </template>

      <div class="modal-actions">
        <button :disabled="loading" @click="load(true)">
          {{ loading ? "加载中…" : data ? "刷新" : "重试" }}
        </button>
        <button @click="emit('close')">关闭</button>
      </div>
    </div>
  </div>
</template>
