import { defineStore } from "pinia";
import { ref } from "vue";
import { api } from "../api";
import type { AccountView, CheckinResult } from "../types";

export const useAccountsStore = defineStore("accounts", () => {
  const accounts = ref<AccountView[]>([]);
  const lastResults = ref<CheckinResult[]>([]);
  const loading = ref(false);

  async function load() {
    accounts.value = await api.listAccounts();
  }

  async function checkinAll() {
    loading.value = true;
    try {
      lastResults.value = await api.checkinAll();
      await load();
      return lastResults.value;
    } finally {
      loading.value = false;
    }
  }

  async function checkinOne(id: string) {
    const result = await api.checkinAccount(id);
    lastResults.value = [result];
    await load();
    return result;
  }

  async function addByLogin(remark: string) {
    const account = await api.loginAccount(remark);
    await load();
    return account;
  }

  async function addByImport(remark: string) {
    const account = await api.importLocalAccount(remark);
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

  return { accounts, lastResults, loading, load, checkinAll, checkinOne, addByLogin, addByImport, toggle, rename, remove, renewDevice };
});
