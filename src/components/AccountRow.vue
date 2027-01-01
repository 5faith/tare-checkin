<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { AccountView } from "../types";
import { useAccountsStore } from "../stores/accounts";
import { api } from "../api";
import CreditsHistoryModal from "./CreditsHistoryModal.vue";
import UsageDashboardModal from "./UsageDashboardModal.vue";
import traeLogo from "../assets/brands/trae.png";
import workbuddyLogo from "../assets/brands/workbuddy.png";

const props = defineProps<{ account: AccountView }>();
const store = useAccountsStore();
const busy = ref(false);
const reloginBusy = ref(false);
const balanceBusy = ref(false);
const balance = ref<number | null>(null);
const showHistory = ref(false);
const showUsage = ref(false);
const confirmDelete = ref(false);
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

// 昵称右侧的状态只短暂展示：正常结果 5 秒后淡出，异常态常显，避免一整天挂着同一句话
const STATUS_VISIBLE_MS = 5000;
const PERSISTENT_STATUSES = ["needs_login", "cooldown", "failed"];

const showStatus = ref(true);
let statusTimer: number | undefined;

const isPersistentStatus = computed(
  () =>
    PERSISTENT_STATUSES.includes(props.account.last_status) ||
    PERSISTENT_STATUSES.includes(props.account.today_status ?? ""),
);

// 状态或积分一变就重新计时，让新结果完整停留一次
const statusKey = computed(() =>
  [props.account.last_status, props.account.today_status, props.account.today_credits].join("|"),
);

function restartStatusTimer() {
  window.clearTimeout(statusTimer);
  showStatus.value = true;
  if (isPersistentStatus.value) return;
  statusTimer = window.setTimeout(() => {
    showStatus.value = false;
  }, STATUS_VISIBLE_MS);
}

watch(statusKey, restartStatusTimer, { immediate: true });

// 单账号签到与一键签到都会写 lastResults：即使结果与上次相同，也重新亮一次状态作为操作反馈
watch(
  () => store.lastResults.find(r => r.account_id === props.account.id),
  result => {
    if (result) restartStatusTimer();
  },
);

onBeforeUnmount(() => window.clearTimeout(statusTimer));

const statusText = () => {
  if (props.account.last_status === "needs_login") return "需重新登录";
  if (props.account.last_status === "cooldown") return "冷却中";
  if (props.account.today_status === "success") return `已签 +${props.account.today_credits ?? 0}`;
  if (props.account.today_status === "already") return "今日已签";
  if (props.account.today_status === "failed") return "签到失败";
  return "未签到";
};

async function loadBalance() {
  balanceBusy.value = true;
  try {
    balance.value = await api.getBalance(props.account.id);
  } catch (e) {
    message.value = String(e);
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

onMounted(refreshAccount);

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
    const r = await store.checkinOne(props.account.id);
    // 签到结果已由昵称右侧的状态表达，底部只在失败时补充原因
    message.value = r.status === "failed" ? r.message ?? "签到失败" : "";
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
    :class="`account-type-${account.account_type}`"
    :style="{ '--brand-logo': `url(${brandLogo})` }"
  >
    <div class="info" title="点击查看历史积分明细" @click="showHistory = true">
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
          <strong>{{ account.remark }}</strong>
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
        <span class="nickname">昵称：{{ displayNickname || "—" }}</span>
        <Transition name="status-fade">
          <span v-if="showStatus" class="status-group">
            <span class="sub-sep">·</span>
            <span class="status" :data-status="account.today_status">{{ statusText() }}</span>
          </span>
        </Transition>
      </span>
      <span class="balance">
        <button class="balance-pill" title="查看历史积分明细" @click.stop="showHistory = true">
          积分 {{ balance === null ? "—" : balance }} <span class="chevron">›</span>
        </button>
        <button class="icon-btn plain usage-btn" title="用量看板" aria-label="用量看板" @click.stop="showUsage = true">
          <svg viewBox="0 0 24 24">
            <path d="M3 3v18h18" /><path d="M7 16v-5" /><path d="M12 16V7" /><path d="M17 16v-8" />
          </svg>
        </button>
        <button class="link" :disabled="balanceBusy" @click.stop="refreshAccount">
          {{ balanceBusy ? "查询中…" : "刷新" }}
        </button>
        <small class="row-message" :title="message">{{ message }}</small>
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
        :disabled="busy || !account.enabled"
        :title="busy ? '签到中…' : '签到'"
        :aria-label="busy ? '签到中…' : '签到'"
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
      <button class="icon-btn danger" title="删除" aria-label="删除" @click="openDelete">
        <svg viewBox="0 0 24 24">
          <path d="M3 6h18" /><path d="M8 6V4h8v2" /><path d="M19 6l-1 14H6L5 6" />
          <path d="M10 11v6" /><path d="M14 11v6" />
        </svg>
      </button>
    </div>
    <CreditsHistoryModal v-if="showHistory" :account="account" @close="showHistory = false" />
    <UsageDashboardModal v-if="showUsage" :account="account" @close="showUsage = false" />
    <div v-if="confirmDelete" class="modal-mask" @click.self="confirmDelete = false">
      <div class="modal">
        <h2>删除账号</h2>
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
