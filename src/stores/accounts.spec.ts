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
      { id: "1", remark: "主账号", enabled: true, last_status: "ready", today_status: null, today_credits: null },
    ]);
    const store = useAccountsStore();
    await store.load();
    expect(store.accounts).toHaveLength(1);
    expect(store.accounts[0].remark).toBe("主账号");
  });

  it("checkin all updates results", async () => {
    invoke.mockResolvedValueOnce([
      { account_id: "1", remark: "主账号", status: "success", credits: 150, error_code: null, message: null },
    ]);
    const store = useAccountsStore();
    const results = await store.checkinAll();
    expect(results[0].status).toBe("success");
    expect(store.lastResults).toHaveLength(1);
  });
});
