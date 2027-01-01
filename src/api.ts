import { invoke } from "@tauri-apps/api/core";
import type { AccountType, AccountView, CheckinResult, CreditPack, RecordView, ScheduleConfig, UsageRange, UsageSummary } from "./types";

export const api = {
  listAccounts: () => invoke<AccountView[]>("list_accounts"),
  loginAccount: (remark: string, accountType: AccountType = "trae", reloginId?: string) =>
    invoke<AccountView>("login_account", { remark, accountType, reloginId: reloginId ?? null }),
  checkinAccount: (id: string) => invoke<CheckinResult>("checkin_account", { id }),
  checkinAll: () => invoke<CheckinResult[]>("checkin_all"),
  getBalance: (id: string) => invoke<number>("get_balance", { id }),
  /** endDate 为锚点日期（YYYY-MM-DD），不传表示今天 */
  getUsage: (id: string, range: UsageRange, endDate?: string) =>
    invoke<UsageSummary>("get_usage", { id, range, endDate: endDate ?? null }),
  getCreditsHistory: (id: string) => invoke<CreditPack[]>("get_credits_history", { id }),
  getHistory: (accountId: string, month: string) => invoke<RecordView[]>("get_history", { accountId, month }),
  getStreak: (accountId: string) => invoke<number>("get_streak", { accountId }),
  setEnabled: (id: string, enabled: boolean) => invoke<void>("set_enabled", { id, enabled }),
  updateRemark: (id: string, remark: string) => invoke<void>("update_remark", { id, remark }),
  refreshNickname: (id: string) => invoke<string | null>("refresh_nickname", { id }),
  deleteAccount: (id: string) => invoke<void>("delete_account", { id }),
  renewDeviceId: (id: string) => invoke<string>("renew_device_id", { id }),
  getMaxAccounts: () => invoke<number>("get_max_accounts"),
  setMaxAccounts: (value: number) => invoke<void>("set_max_accounts", { value }),
  getSchedule: () => invoke<ScheduleConfig>("get_schedule"),
  setSchedule: (enabled: boolean, time: string) => invoke<void>("set_schedule", { enabled, time }),
  setAutoStart: (enabled: boolean) => invoke<void>("set_auto_start", { enabled }),
};
