<script setup lang="ts">
import { ref } from "vue";
import { useAccountsStore } from "../stores/accounts";

const emit = defineEmits<{ close: [] }>();
const store = useAccountsStore();
const remark = ref("");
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
    await store.addByLogin(remark.value.trim());
    emit("close");
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}

async function importLocal() {
  if (!validate()) return;
  busy.value = true;
  error.value = "";
  try {
    await store.addByImport(remark.value.trim());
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
      <label>备注名<input v-model="remark" placeholder="例如：主账号" /></label>
      <p v-if="error" class="error">{{ error }}</p>
      <div class="modal-actions">
        <button class="primary" :disabled="busy" @click="login">内嵌登录</button>
        <button :disabled="busy" @click="importLocal">导入本机客户端</button>
        <button :disabled="busy" @click="emit('close')">取消</button>
      </div>
    </div>
  </div>
</template>
