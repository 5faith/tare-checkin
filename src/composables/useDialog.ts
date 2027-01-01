import { nextTick, onBeforeUnmount, watch, type Ref } from "vue";

const FOCUSABLE =
  'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/**
 * 弹层的键盘与焦点约定：打开时把焦点移入面板，Tab 在面板内循环，
 * Esc 关闭，关闭后焦点还给触发它的元素。
 * `open` 传入常开标记时（弹层组件自身承载挂载/卸载），打开即生效。
 */
export function useDialog(open: Ref<boolean>, panel: Ref<HTMLElement | null>, close: () => void) {
  let restore: HTMLElement | null = null;

  function focusables(): HTMLElement[] {
    if (!panel.value) return [];
    return [...panel.value.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(el => el.offsetParent !== null);
  }

  watch(
    open,
    async (value, previous) => {
      if (value) {
        restore = document.activeElement instanceof HTMLElement ? document.activeElement : null;
        await nextTick();
        const first = focusables()[0];
        (first ?? panel.value)?.focus();
      } else if (previous) {
        // 触发元素可能随着列表刷新被替换，只有还挂在文档上才回焦
        if (restore?.isConnected) restore.focus();
        restore = null;
      }
    },
    { immediate: true },
  );

  onBeforeUnmount(() => {
    if (restore?.isConnected) restore.focus();
  });

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.stopPropagation();
      close();
      return;
    }
    if (event.key !== "Tab") return;
    const items = focusables();
    if (!items.length) {
      event.preventDefault();
      panel.value?.focus();
      return;
    }
    const first = items[0];
    const last = items[items.length - 1];
    const active = document.activeElement;
    if (event.shiftKey && (active === first || active === panel.value)) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && active === last) {
      event.preventDefault();
      first.focus();
    }
  }

  return { onKeydown };
}
