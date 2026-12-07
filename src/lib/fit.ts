// A small window's middle part (Download file info, Download video): when what it holds grows
// (the "a file with this name is already there" choice, more options, a note), the window grows
// with it, so its buttons stay in view; past the screen's room, the part scrolls instead and the
// buttons stay where they are.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { LogicalSize } from "@tauri-apps/api/dpi";
import { inTauri } from "$lib/api";

/// Svelte action for the scrolling middle part: `use:fitWindow`.
export function fitWindow(el: HTMLElement) {
  if (!inTauri) return {};
  let growing = false;
  const check = async () => {
    const need = el.scrollHeight - el.clientHeight;
    if (need <= 1 || growing) return;
    const room = Math.max(window.innerHeight, (screen.availHeight || 900) - 60);
    const height = Math.min(room, window.innerHeight + need);
    if (height <= window.innerHeight) return;
    growing = true;
    try {
      await getCurrentWindow().setSize(new LogicalSize(window.innerWidth, height));
    } catch {
      // Not allowed or not a window: the part scrolls.
    } finally {
      growing = false;
    }
  };
  // Its pieces change size (a note's text), or come and go (the choice when a file is there).
  const sizes = new ResizeObserver(() => check());
  const watch = () => {
    for (const c of el.children) sizes.observe(c);
  };
  const changes = new MutationObserver(() => {
    watch();
    check();
  });
  watch();
  changes.observe(el, { childList: true, subtree: true });
  check();
  return {
    destroy() {
      sizes.disconnect();
      changes.disconnect();
    },
  };
}
