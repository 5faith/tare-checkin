import { describe, expect, it, vi, beforeEach } from "vitest";
import { setActivePinia, createPinia } from "pinia";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

import { useAccountsStore } from "./accounts";

describe("accounts store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    invoke.mockReset();
  });

  it("loads accounts", async () => {
    invoke.mockResolvedValueOnce([
      { id: "1", remark: "主账号", enabled: true, last_status: "ready", today_status: null, today_credits: null, account_type: "trae" },
    ]);
    const store = useAccountsStore();
    await store.load();
    expect(store.accounts).toHaveLength(1);
    expect(store.accounts[0].remark).toBe("主账号");
  });

  it("checkin all 逐个账号签到，跳过停用账号并汇总结果", async () => {
    const base = { today_status: null, today_credits: null, account_type: "trae", cooldown_until: null, last_message: null };
    invoke.mockResolvedValueOnce([
      { ...base, id: "1", remark: "主账号", enabled: true, last_status: "ready" },
      { ...base, id: "2", remark: "副账号", enabled: false, last_status: "ready" },
    ]);
    invoke.mockResolvedValueOnce({
      account_id: "1",
      remark: "主账号",
      status: "success",
      credits: 150,
      error_code: null,
      message: null,
    });
    invoke.mockResolvedValueOnce([]);
    const store = useAccountsStore();
    await store.load();
    const results = await store.checkinAll();
    // 停用的账号不发请求，只签启用的那一个
    expect(results).toHaveLength(1);
    expect(results[0].status).toBe("success");
    expect(store.lastResults).toHaveLength(1);
    expect(store.summary).toHaveLength(1);
    expect(store.done).toBe(1);
    expect(store.total).toBe(1);
    expect(store.loading).toBe(false);
  });

  it("passes account type and relogin id to login command", async () => {
    invoke.mockResolvedValueOnce({ id: "2", remark: "工作号", account_type: "workbuddy" });
    invoke.mockResolvedValueOnce([]);
    const store = useAccountsStore();
    await store.addByLogin("工作号", "workbuddy", "acc-1");
    expect(invoke).toHaveBeenNthCalledWith(1, "login_account", {
      remark: "工作号",
      accountType: "workbuddy",
      reloginId: "acc-1",
    });
  });
});
