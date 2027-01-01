import { defineStore } from "pinia";
import { ref } from "vue";
import { api } from "../api";
import type { AccountType, AccountView, CheckinResult } from "../types";

export const useAccountsStore = defineStore("accounts", () => {
  const accounts = ref<AccountView[]>([]);
  const lastResults = ref<CheckinResult[]>([]);
  const loading = ref(false);
  /** 一键签到正在处理的账号，供列表里的行显示「签到中…」 */
  const activeId = ref<string | null>(null);
  const done = ref(0);
  const total = ref(0);
  /** 最近一次一键签到的结果，供汇总条展示；关闭后置空 */
  const summary = ref<CheckinResult[] | null>(null);
  let cancelled = false;

  async function load() {
    accounts.value = await api.listAccounts();
  }

  /**
   * 逐个账号串行签到：每签完一个就更新进度，用户可以中途停止，
   * 下一个账号不会再发请求。
   */
  async function checkinAll() {
    if (loading.value) return lastResults.value;
    const queue = accounts.value.filter(a => a.enabled);
    lastResults.value = [];
    summary.value = null;
    done.value = 0;
    total.value = queue.length;
    cancelled = false;
    loading.value = true;
    try {
      for (const account of queue) {
        if (cancelled) break;
        activeId.value = account.id;
        try {
          const result = await api.checkinAccount(account.id);
          lastResults.value = [...lastResults.value, result];
        } catch (e) {
          console.warn("[account] 单个账号签到失败", account.id, e);
          lastResults.value = [
            ...lastResults.value,
            {
              account_id: account.id,
              remark: account.remark,
              status: "failed",
              credits: 0,
              error_code: null,
              message: String(e),
            },
          ];
        }
        done.value += 1;
      }
      summary.value = lastResults.value;
      await load();
      return lastResults.value;
    } finally {
      loading.value = false;
      activeId.value = null;
    }
  }

  function stopCheckinAll() {
    if (loading.value) {
      cancelled = true;
      console.info("[account] 一键签到已请求停止");
    }
  }

  function dismissSummary() {
    summary.value = null;
  }

  async function checkinOne(id: string) {
    const result = await api.checkinAccount(id);
    // 单行签到按账号合并结果，避免冲掉同一批里其它账号的状态
    lastResults.value = [...lastResults.value.filter(r => r.account_id !== id), result];
    await load();
    return result;
  }

  async function addByLogin(remark: string, accountType: AccountType = "trae", reloginId?: string) {
    const account = await api.loginAccount(remark, accountType, reloginId);
    await load();
    return account;
  }

  async function toggle(id: string, enabled: boolean) {
    await api.setEnabled(id, enabled);
    await load();
  }

  async function rename(id: string, remark: string) {
    await api.updateRemark(id, remark);
    await load();
  }

  async function remove(id: string) {
    await api.deleteAccount(id);
    await load();
  }

  async function renewDevice(id: string) {
    return api.renewDeviceId(id);
  }

  return {
    accounts,
    lastResults,
    loading,
    activeId,
    done,
    total,
    summary,
    load,
    checkinAll,
    stopCheckinAll,
    dismissSummary,
    checkinOne,
    addByLogin,
    toggle,
    rename,
    remove,
    renewDevice,
  };
});
