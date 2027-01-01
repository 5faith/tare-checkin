export type AccountType = "trae" | "workbuddy";

export interface AccountView {
  id: string;
  remark: string;
  nickname: string | null;
  enabled: boolean;
  last_status: string;
  today_status: string | null;
  today_credits: number | null;
  account_type: AccountType;
  /** 冷却结束的 Unix 秒时间戳；不在冷却中时为 null */
  cooldown_until: number | null;
  /** 最近一次签到失败的服务端原文，用于悬停展示与排障 */
  last_message: string | null;
}

export interface CheckinResult {
  account_id: string;
  remark: string;
  status: "success" | "already" | "failed" | "skipped";
  credits: number;
  error_code: string | null;
  message: string | null;
}

export interface RecordView {
  date: string;
  status: string;
  credits: number;
  error_code: string | null;
  message: string | null;
  /** manual：手动签到；scheduled：定时签到 */
  source: string;
}

export interface ScheduleConfig {
  enabled: boolean;
  time: string;
  auto_start: boolean;
}

export type UsageRange = "today" | "7d" | "30d";

export interface UsageBucket {
  label: string;
  credits: number;
  projects: number;
}

export interface ModelUsage {
  name: string;
  credits: number;
  projects: number;
}

export interface QuotaOverview {
  plan: string | null;
  used: number;
  total: number;
  remaining: number;
}

export interface UsageSummary {
  range: UsageRange;
  total_credits: number;
  /** 项目数（用量接口的首层聚合条数） */
  project_count: number;
  avg_daily_credits: number | null;
  buckets: UsageBucket[];
  models: ModelUsage[];
  /** 是否提供按日/按模型明细；WorkBuddy 无明细接口时为 false */
  detail_available: boolean;
  notice: string | null;
  quota: QuotaOverview | null;
  quota_packages: CreditPack[];
}

export interface CreditPack {
  title: string;
  expire_time: number;
  total: number;
  used: number;
}
