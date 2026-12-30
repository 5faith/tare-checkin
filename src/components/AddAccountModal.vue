<script setup lang="ts">
import { ref } from "vue";
import type { AccountType } from "../types";
import { useAccountsStore } from "../stores/accounts";

const emit = defineEmits<{ close: [] }>();
const store = useAccountsStore();
const remark = ref("");
const accountType = ref<AccountType>("trae");
const busy = ref(false);
const error = ref("");

function validate(): boolean {
  if (remark.value.trim()) return true;
  // 空备注直接返回会让按钮看起来“没反应”，这里给出明确提示
  error.value = "请先填写备注名";
  return false;
}

async function login() {
  if (!validate()) return;
  busy.value = true;
  error.value = "";
  try {
    console.info("[account] 内嵌登录", { remark: remark.value.trim(), accountType: accountType.value });
    await store.addByLogin(remark.value.trim(), accountType.value);
    emit("close");
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="modal-mask">
    <div class="modal">
      <h2>添加账号</h2>
      <div class="type-select" role="radiogroup" aria-label="账号类型">
        <button
          type="button"
          role="radio"
          :aria-checked="accountType === 'trae'"
          :class="{ active: accountType === 'trae' }"
          :disabled="busy"
          @click="accountType = 'trae'"
        >
          Trae
        </button>
        <button
          type="button"
          role="radio"
          :aria-checked="accountType === 'workbuddy'"
          :class="{ active: accountType === 'workbuddy' }"
          :disabled="busy"
          @click="accountType = 'workbuddy'"
        >
          WorkBuddy
        </button>
      </div>
      <label>备注名<input v-model="remark" placeholder="例如：主账号" /></label>
      <p class="hint">将在内嵌窗口打开 {{ accountType === "workbuddy" ? "WorkBuddy" : "Trae" }} 登录页</p>
      <p v-if="error" class="error">{{ error }}</p>
      <div class="modal-actions">
        <button class="primary" :disabled="busy" @click="login">{{ busy ? "等待登录…" : "内嵌登录" }}</button>
        <button :disabled="busy" @click="emit('close')">取消</button>
      </div>
    </div>
  </div>
</template>
