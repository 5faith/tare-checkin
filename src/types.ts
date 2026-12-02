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
}

export interface CreditPack {
  title: string;
  expire_time: number;
  total: number;
  used: number;
}
