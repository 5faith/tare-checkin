import { defineStore } from "pinia";
import { api } from "../api";
import type { UsageRange, UsageSummary } from "../types";

// 按“账号 + 范围”缓存到内存，应用退出即清；不做持久化，避免保存用量明细
export const useUsageStore = defineStore("usage", {
  state: () => ({
    cache: {} as Record<string, UsageSummary>,
    loading: {} as Record<string, boolean>,
    errors: {} as Record<string, string>,
  }),
  actions: {
    key(accountId: string, range: UsageRange) {
      return `${accountId}:${range}`;
    },
    async load(accountId: string, range: UsageRange, force = false) {
      const key = this.key(accountId, range);
      if (this.loading[key]) return;
      if (!force && this.cache[key]) return;
      this.loading[key] = true;
      this.errors[key] = "";
      try {
        this.cache[key] = await api.getUsage(accountId, range);
        console.info("[usage] 用量加载完成", accountId, range, this.cache[key].total_credits);
      } catch (e) {
        this.errors[key] = String(e);
        console.warn("[usage] 用量加载失败", accountId, range, e);
      } finally {
        this.loading[key] = false;
      }
    },
  },
});
