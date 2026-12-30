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

/** 本地日期转 YYYY-MM-DD，避免 toISOString 的时区偏移 */
function localDate(d: Date) {
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

const today = localDate(new Date());
const range = ref<UsageRange>("today");
// 锚点日期：今日/7 天/30 天都以它为止，默认今天
const date = ref(today);

// 自绘日历：点一下打开、再点一下关闭，便于控制交互与样式
const pickerOpen = ref(false);
const viewMonth = ref(new Date());

/** 打开时定位到所选日期所在月份 */
function togglePicker() {
  if (pickerOpen.value) {
    pickerOpen.value = false;
    return;
  }
  const [y, m] = date.value.split("-").map(Number);
  viewMonth.value = new Date(y, (m || 1) - 1, 1);
  pickerOpen.value = true;
}

function shiftMonth(delta: number) {
  viewMonth.value = new Date(viewMonth.value.getFullYear(), viewMonth.value.getMonth() + delta, 1);
}

/** 周一开头的 7 列日期格，月初前的空位为 null */
const calendarDays = computed<(string | null)[]>(() => {
  const first = viewMonth.value;
  const offset = (first.getDay() + 6) % 7;
  const total = new Date(first.getFullYear(), first.getMonth() + 1, 0).getDate();
  const cells: (string | null)[] = Array(offset).fill(null);
  for (let i = 1; i <= total; i += 1) {
    cells.push(localDate(new Date(first.getFullYear(), first.getMonth(), i)));
  }
  return cells;
});

const monthLabel = computed(
  () => `${viewMonth.value.getFullYear()}-${String(viewMonth.value.getMonth() + 1).padStart(2, "0")}`,
);

/** 不允许翻到未来月份 */
const canNextMonth = computed(() => {
  const [y, m] = today.split("-").map(Number);
  const current = viewMonth.value;
  return current.getFullYear() < y || (current.getFullYear() === y && current.getMonth() < m - 1);
});

function pickDate(day: string) {
  date.value = day;
  pickerOpen.value = false;
}
const cacheKey = computed(() => store.key(props.account.id, range.value, date.value));
const data = computed(() => store.cache[cacheKey.value]);
const loading = computed(() => store.loading[cacheKey.value] ?? false);
const error = computed(() => store.errors[cacheKey.value] ?? "");

// 有缓存时先展示旧数据，同时后台刷新；无缓存时才显示加载中
function load(force = false) {
  store.load(props.account.id, range.value, date.value, force);
}

onMounted(() => load(!!data.value));
watch([range, date], () => load(!!data.value));

/** 把当前范围换算成 MM-DD 区间文案，配合日期选择器看清实际统计的区间 */
const rangeText = computed(() => {
  const days = range.value === "today" ? 1 : range.value === "7d" ? 7 : 30;
  const [y, m, d] = date.value.split("-").map(Number);
  const end = new Date(y, (m || 1) - 1, d || 1);
  const start = new Date(end.getTime() - (days - 1) * 86400000);
  const short = (v: Date) => localDate(v).slice(5);
  return days === 1 ? `${short(end)} 当天` : `${short(start)} ~ ${short(end)}`;
});

const maxBucket = computed(() => Math.max(0.001, ...(data.value?.buckets.map(b => b.credits) ?? [])));
const quotaPercent = computed(() => {
  const q = data.value?.quota;
  if (!q || q.total <= 0) return 0;
  return Math.min(100, Math.max(0, (q.used / q.total) * 100));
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

      <div class="usage-date">
        <div class="usage-date-field">
          <button type="button" class="usage-date-btn" :class="{ open: pickerOpen }" @click="togglePicker">
            <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
              <rect x="3" y="5" width="18" height="16" rx="2" />
              <path d="M3 10h18M8 3v4M16 3v4" />
            </svg>
            <span>{{ date }}</span>
          </button>

          <div v-if="pickerOpen" class="usage-calendar-mask" @click="pickerOpen = false"></div>
          <div v-if="pickerOpen" class="usage-calendar">
            <div class="usage-calendar-head">
              <button type="button" @click="shiftMonth(-1)">‹</button>
              <span>{{ monthLabel }}</span>
              <button type="button" :disabled="!canNextMonth" @click="shiftMonth(1)">›</button>
            </div>
            <div class="usage-calendar-week">
              <span v-for="w in ['一', '二', '三', '四', '五', '六', '日']" :key="w">{{ w }}</span>
            </div>
            <div class="usage-calendar-grid">
              <button
                v-for="(day, i) in calendarDays"
                :key="i"
                type="button"
                :disabled="!day || day > today"
                :class="{ selected: day === date }"
                @click="day && pickDate(day)"
              >
                {{ day ? Number(day.slice(8)) : "" }}
              </button>
            </div>
          </div>
        </div>
        <span class="hint">{{ rangeText }}</span>
        <button v-if="date !== today" class="usage-today-btn" @click="date = today">回到今天</button>
      </div>

      <p v-if="error" class="error">{{ error }}</p>
      <div v-if="!data && loading" class="hint">加载中…</div>

      <template v-if="data">
        <div v-if="data.quota" class="usage-quota">
          <div class="usage-quota-head">
            <strong>{{ data.quota.plan || "额度概览" }}</strong>
            <span>剩余 {{ fmt(data.quota.remaining) }} / {{ fmt(data.quota.total) }}</span>
          </div>
          <div class="usage-quota-bar"><i :style="{ width: `${quotaPercent}%` }"></i></div>
          <small>已用 {{ fmt(data.quota.used) }} · 剩余 {{ fmt(data.quota.remaining) }}</small>
        </div>

        <template v-if="data.detail_available === false">
          <p class="hint usage-notice">{{ data.notice || "暂无用量明细" }}</p>
          <div v-if="data.quota_packages?.length" class="usage-models">
            <h3>套餐分布</h3>
            <ul>
              <li v-for="(p, i) in data.quota_packages" :key="i">
                <span>{{ p.title }}</span>
                <span>剩余 {{ fmt(Math.max(p.total - p.used, 0)) }}/{{ fmt(p.total) }}</span>
              </li>
            </ul>
          </div>
        </template>

        <template v-else>
          <div class="usage-summary">
            <div class="usage-stat">
              <strong>{{ fmt(data.total_credits) }}</strong>
              <span>消耗积分</span>
            </div>
            <div class="usage-stat">
              <strong>{{ data.project_count }}</strong>
              <span>项目数</span>
            </div>
            <div v-if="data.avg_daily_credits !== null" class="usage-stat">
              <strong>{{ fmt(data.avg_daily_credits) }}</strong>
              <span>日均消耗</span>
            </div>
          </div>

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
                    :title="`${b.label}：${fmt(b.credits)} 积分 · ${b.projects} 个项目`"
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
                <span>{{ fmt(m.credits) }} 积分 · {{ m.projects }} 个项目</span>
              </li>
              <li v-if="!data.models.length" class="hint">该区间暂无用量</li>
            </ul>
          </div>
        </template>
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
