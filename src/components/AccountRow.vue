<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import type { AccountView } from "../types";
import { useAccountsStore } from "../stores/accounts";
import { useDialog } from "../composables/useDialog";
import { api } from "../api";
import CreditsHistoryModal from "./CreditsHistoryModal.vue";
import UsageDashboardModal from "./UsageDashboardModal.vue";
import traeLogo from "../assets/brands/trae.png";
import workbuddyLogo from "../assets/brands/workbuddy.png";

const props = defineProps<{ account: AccountView }>();
const store = useAccountsStore();
const busy = ref(false);
const reloginBusy = ref(false);
const renewBusy = ref(false);
const balanceBusy = ref(false);
const balance = ref<number | null>(null);
const balanceError = ref("");
const showHistory = ref(false);
const showUsage = ref(false);
const confirmDelete = ref(false);
const confirmRenew = ref(false);
const deleting = ref(false);
const message = ref("");
const deleteError = ref("");
const nickname = ref<string | null>(props.account.nickname);
const editing = ref(false);
const draft = ref("");
const saving = ref(false);

// 列表刷新后 props 会更新，但首次拉取的昵称保存在本地 ref，优先用 props 里的持久化值
const displayNickname = computed(() => props.account.nickname ?? nickname.value);
const brandLogo = computed(() => (props.account.account_type === "workbuddy" ? workbuddyLogo : traeLogo));
const typeLabel = computed(() => (props.account.account_type === "workbuddy" ? "WorkBuddy" : "Trae"));

// 冷却结束时间由后端下发，前端每 30 秒重算一次，到点自动回到「未签到」
const COOLDOWN_TICK_MS = 30_000;
const nowSec = ref(Math.floor(Date.now() / 1000));
let ticker: number | undefined;

const cooldownLeft = computed(() => Math.max((props.account.cooldown_until ?? 0) - nowSec.value, 0));

function durationText(secs: number) {
  if (secs >= 3600) return `${Math.ceil(secs / 3600)} 小时`;
  return `${Math.max(Math.ceil(secs / 60), 1)} 分钟`;
}

/** 单账号签到与一键签到共用：正在处理的这一行显示签到中 */
const pending = computed(() => busy.value || store.activeId === props.account.id);

type Tone = "positive" | "negative" | "strong" | "muted";

/**
 * 当日签到结论的唯一宿主：常显，不自动隐藏。
 * 优先表达需要用户处理的状态，其次才是今天的结果。
 */
const status = computed<{ text: string; tone: Tone }>(() => {
  const a = props.account;
  if (pending.value) return { text: "签到中…", tone: "muted" };
  if (!a.enabled) return { text: "已停用", tone: "muted" };
  if (a.last_status === "needs_login") return { text: "需重新登录", tone: "negative" };
  if (a.last_status === "device_mismatch") return { text: "设备号被拒", tone: "negative" };
  if (a.last_status === "cooldown" && cooldownLeft.value > 0) {
    return { text: `冷却中 · 剩 ${durationText(cooldownLeft.value)}`, tone: "strong" };
  }
  if (a.today_status === "success") return { text: `已签 +${a.today_credits ?? 0}`, tone: "positive" };
  if (a.today_status === "already") return { text: "今日已签", tone: "positive" };
  // error = 登录有效但这次请求失败，按失败表达，不能伪装成「还没签」
  if (a.today_status === "failed" || a.last_status === "error") return { text: "签到失败", tone: "negative" };
  if (a.last_status === "ready" || a.last_status === "") return { text: "未签到", tone: "muted" };
  return { text: "状态未知", tone: "muted" };
});

/** 积分区三态分开：加载中 / 已取到 / 查询失败可重试，不再共用一个「—」 */
const balanceText = computed(() => {
  if (balance.value !== null) return `积分 ${balance.value}`;
  if (balanceError.value) return "积分 重试";
  return balanceBusy.value ? "积分 …" : "积分 —";
});

/** 结论只说用户能据此行动的判断，服务端原文与剩余时间放悬停 */
const statusTitle = computed(() => {
  const parts: string[] = [status.value.text];
  if (props.account.last_message) parts.push(props.account.last_message);
  if (props.account.last_status === "cooldown" && cooldownLeft.value > 0) {
    parts.push(`${durationText(cooldownLeft.value)}后自动解除`);
  }
  return parts.join(" · ");
});

const deletePanel = ref<HTMLElement | null>(null);
const renewPanel = ref<HTMLElement | null>(null);
const deleteDialog = useDialog(confirmDelete, deletePanel, () => (confirmDelete.value = false));
const renewDialog = useDialog(confirmRenew, renewPanel, () => (confirmRenew.value = false));

async function loadBalance() {
  balanceBusy.value = true;
  try {
    balance.value = await api.getBalance(props.account.id);
    balanceError.value = "";
    message.value = "";
  } catch (e) {
    // 积分查询失败由胶囊自己承载「重试」，不再往行尾堆第二条错误
    balanceError.value = String(e);
  } finally {
    balanceBusy.value = false;
  }
}

async function loadNickname() {
  if (props.account.nickname || props.account.last_status === "needs_login") return;
  try {
    const name = await api.refreshNickname(props.account.id);
    nickname.value = name;
    console.info("[account] 昵称加载完成", props.account.id, name);
  } catch (e) {
    // 昵称仅用于展示，失败不影响签到和积分查询，不弹错误提示
    console.warn("[account] 昵称加载失败", props.account.id, e);
  }
}

function refreshAccount() {
  loadBalance();
  loadNickname();
}

onMounted(() => {
  refreshAccount();
  ticker = window.setInterval(() => {
    nowSec.value = Math.floor(Date.now() / 1000);
  }, COOLDOWN_TICK_MS);
});

onBeforeUnmount(() => window.clearInterval(ticker));

function startEdit() {
  draft.value = props.account.remark;
  editing.value = true;
}

function cancelEdit() {
  editing.value = false;
  message.value = "";
}

// 中文输入法按 Enter/ Esc 是在处理候选词，不能当作保存/取消
function onEnterSave(e: KeyboardEvent) {
  if (!e.isComposing) saveRemark();
}

function onEsc(e: KeyboardEvent) {
  if (!e.isComposing) cancelEdit();
}

async function saveRemark() {
  const value = draft.value.trim();
  if (!value) {
    message.value = "别称不能为空";
    return;
  }
  if (value === props.account.remark) {
    editing.value = false;
    return;
  }
  saving.value = true;
  try {
    await store.rename(props.account.id, value);
    console.info("[account] 别称已更新", props.account.id, value);
    editing.value = false;
    message.value = "";
  } catch (e) {
    message.value = String(e);
  } finally {
    saving.value = false;
  }
}

async function checkin() {
  busy.value = true;
  try {
    await store.checkinOne(props.account.id);
    message.value = "";
  } catch (e) {
    message.value = String(e);
  } finally {
    busy.value = false;
  }
}

// 登录失效时提供一键重登：打开登录窗口，用同一账号重新获取凭据
async function relogin() {
  reloginBusy.value = true;
  message.value = "";
  try {
    console.info("[account] 打开重新登录窗口", props.account.id, props.account.account_type);
    await store.addByLogin(props.account.remark, props.account.account_type, props.account.id);
    message.value = "登录已更新";
  } catch (e) {
    message.value = String(e);
  } finally {
    reloginBusy.value = false;
  }
}

// 设备号被拒时唯一的自救路径：换设备号后立刻重试一次签到
async function renewDevice() {
  confirmRenew.value = false;
  renewBusy.value = true;
  message.value = "";
  try {
    console.info("[account] 重置设备号", props.account.id);
    await store.renewDevice(props.account.id);
    await store.checkinOne(props.account.id);
    await store.load();
  } catch (e) {
    message.value = String(e);
  } finally {
    renewBusy.value = false;
  }
}

function openDelete() {
  deleteError.value = "";
  confirmDelete.value = true;
}

async function removeAccount() {
  deleting.value = true;
  try {
    await store.remove(props.account.id);
  } catch (e) {
    deleteError.value = String(e);
    deleting.value = false;
  }
}
</script>

<template>
  <li
    class="account-row"
    :class="[`account-type-${account.account_type}`, { 'is-disabled': !account.enabled }]"
    :style="{ '--brand-logo': `url(${brandLogo})` }"
  >
    <div class="info">
      <div class="name-line">
        <template v-if="editing">
          <input
            v-model="draft"
            class="remark-input"
            maxlength="20"
            @click.stop
            @keydown.enter="onEnterSave"
            @keydown.esc="onEsc"
          />
          <button
            class="icon-btn plain"
            :disabled="saving"
            :title="saving ? '保存中…' : '保存'"
            :aria-label="saving ? '保存中…' : '保存'"
            @click.stop="saveRemark"
          >
            <svg viewBox="0 0 24 24"><path d="M20 6 9 17l-5-5" /></svg>
          </button>
          <button class="icon-btn plain" :disabled="saving" title="取消" aria-label="取消" @click.stop="cancelEdit">
            <svg viewBox="0 0 24 24"><path d="M18 6 6 18" /><path d="m6 6 12 12" /></svg>
          </button>
        </template>
        <template v-else>
          <strong :title="account.remark">{{ account.remark }}</strong>
          <span class="type-badge">{{ typeLabel }}</span>
          <button class="icon-btn plain" title="修改别称" aria-label="修改别称" @click.stop="startEdit">
            <svg viewBox="0 0 24 24">
              <path d="M12 20h9" />
              <path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z" />
            </svg>
          </button>
        </template>
      </div>
      <span class="sub-line">
        <span class="nickname">{{ displayNickname || "昵称未知" }}</span>
        <span class="status-group">
          <span class="status" :data-tone="status.tone" :title="statusTitle">{{ status.text }}</span>
        </span>
      </span>
      <span class="balance">
        <button
          class="balance-pill"
          :class="{ failed: Boolean(balanceError) }"
          :title="balanceError || '查看历史积分明细'"
          @click.stop="balanceError ? refreshAccount() : (showHistory = true)"
        >
          {{ balanceText }} <span class="chevron">›</span>
        </button>
        <button class="icon-btn plain usage-btn" title="用量看板" aria-label="用量看板" @click.stop="showUsage = true">
          <svg viewBox="0 0 24 24">
            <path d="M3 3v18h18" /><path d="M7 16v-5" /><path d="M12 16V7" /><path d="M17 16v-8" />
          </svg>
        </button>
        <button class="link" :disabled="balanceBusy" @click.stop="refreshAccount">
          {{ balanceBusy ? "查询中…" : "刷新" }}
        </button>
        <button
          v-if="account.last_status === 'device_mismatch'"
          class="status-action"
          :disabled="renewBusy"
          title="换一个新的设备号并立刻重试签到"
          @click.stop="confirmRenew = true"
        >
          {{ renewBusy ? "重置中…" : "重置设备号" }}
        </button>
        <small v-if="message" class="row-message" :title="message">{{ message }}</small>
      </span>
    </div>
    <div class="row-actions">
      <button
        v-if="account.last_status === 'needs_login'"
        class="icon-btn"
        :disabled="reloginBusy"
        :title="reloginBusy ? '等待登录…' : '重新登录'"
        :aria-label="reloginBusy ? '等待登录…' : '重新登录'"
        @click="relogin"
      >
        <svg viewBox="0 0 24 24">
          <path d="M15 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-4" />
          <path d="m10 17 5-5-5-5" /><path d="M15 12H3" />
        </svg>
      </button>
      <button
        class="icon-btn"
        :disabled="busy || !account.enabled || store.loading"
        :title="store.loading ? '批量签到进行中，请等待' : busy ? '签到中…' : '签到'"
        :aria-label="store.loading ? '排队中' : busy ? '签到中…' : '签到'"
        @click="checkin"
      >
        <svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9" /><path d="m8.5 12.5 2.5 2.5 4.5-5" /></svg>
      </button>
      <button
        class="icon-btn"
        :title="account.enabled ? '停用' : '启用'"
        :aria-label="account.enabled ? '停用' : '启用'"
        @click="store.toggle(account.id, !account.enabled)"
      >
        <svg v-if="account.enabled" viewBox="0 0 24 24">
          <rect x="6" y="4" width="4" height="16" rx="1" /><rect x="14" y="4" width="4" height="16" rx="1" />
        </svg>
        <svg v-else viewBox="0 0 24 24"><path d="m8 5 11 7-11 7Z" /></svg>
      </button>
      <span class="row-divider" aria-hidden="true"></span>
      <button class="icon-btn danger" title="删除" aria-label="删除" @click="openDelete">
        <svg viewBox="0 0 24 24">
          <path d="M3 6h18" /><path d="M8 6V4h8v2" /><path d="M19 6l-1 14H6L5 6" />
          <path d="M10 11v6" /><path d="M14 11v6" />
        </svg>
      </button>
    </div>
    <CreditsHistoryModal v-if="showHistory" :account="account" @close="showHistory = false" />
    <UsageDashboardModal v-if="showUsage" :account="account" @close="showUsage = false" />
    <div v-if="confirmRenew" class="modal-mask" @click.self="confirmRenew = false" @keydown="renewDialog.onKeydown">
      <div
        ref="renewPanel"
        class="modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="renew-modal-title"
        tabindex="-1"
      >
        <h2 id="renew-modal-title">重置设备号</h2>
        <p class="hint">
          会为“{{ account.remark }}”生成新的设备号并立刻重新签到。等于换一台设备登录，平台可能要求二次验证。
        </p>
        <div class="modal-actions">
          <button class="primary" :disabled="renewBusy" @click="renewDevice">
            {{ renewBusy ? "重置中…" : "确认重置并重试" }}
          </button>
          <button :disabled="renewBusy" @click="confirmRenew = false">取消</button>
        </div>
      </div>
    </div>
    <div v-if="confirmDelete" class="modal-mask" @click.self="confirmDelete = false" @keydown="deleteDialog.onKeydown">
      <div
        ref="deletePanel"
        class="modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="delete-modal-title"
        tabindex="-1"
      >
        <h2 id="delete-modal-title">删除账号</h2>
        <p class="hint">确定删除“{{ account.remark }}”吗？签到历史也会一并删除，且不可恢复。</p>
        <p v-if="deleteError" class="error">{{ deleteError }}</p>
        <div class="modal-actions">
          <button class="danger" :disabled="deleting" @click="removeAccount">
            {{ deleting ? "删除中…" : "确认删除" }}
          </button>
          <button :disabled="deleting" @click="confirmDelete = false">取消</button>
        </div>
      </div>
    </div>
  </li>
</template>
