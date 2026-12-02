export interface AccountView {
  id: string;
  remark: string;
  nickname: string | null;
  enabled: boolean;
  last_status: string;
  today_status: string | null;
  today_credits: number | null;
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

export interface TokenUsage {
  input: number;
  output: number;
  cache_read: number;
  cache_write: number;
}

export interface UsageBucket {
  label: string;
  credits: number;
  sessions: number;
}

export interface ModelUsage {
  name: string;
  credits: number;
  sessions: number;
}

export interface UsageSummary {
  range: UsageRange;
  total_credits: number;
  session_count: number;
  avg_daily_credits: number | null;
  tokens: TokenUsage;
  buckets: UsageBucket[];
  models: ModelUsage[];
}

export interface CreditPack {
  title: string;
  expire_time: number;
  total: number;
  used: number;
}
