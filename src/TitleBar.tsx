import { createSignal, onCleanup, onMount } from "solid-js";
import { getCurrentWindow } from "@tauri-apps/api/window";

// Custom title bar (window has decorations: false). Dragging and double-click-to-maximize
// come from data-tauri-drag-region; resize borders, shadow and Windows snap stay native.
export default function TitleBar() {
  const win = getCurrentWindow();
  const [maxed, setMaxed] = createSignal(false);
  onMount(async () => {
    const sync = async () => setMaxed(await win.isMaximized());
    sync();
    const un = await win.onResized(sync);
    onCleanup(un);
  });
  const btn = "w-11 h-full grid place-items-center text-zinc-400 hover:bg-zinc-700 hover:text-zinc-100";
  return (
    <div data-tauri-drag-region class="h-8 shrink-0 flex items-center bg-zinc-950 select-none">
      <span data-tauri-drag-region class="flex-1 pl-3 text-xs text-zinc-400">PulseRequest</span>
      <button class={btn} title="Minimieren" onClick={() => win.minimize()}>
        <svg width="10" height="10" viewBox="0 0 10 10"><path d="M0 5h10" stroke="currentColor" /></svg>
      </button>
      <button class={btn} title={maxed() ? "Wiederherstellen" : "Maximieren"} onClick={() => win.toggleMaximize()}>
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor">
          {maxed() ? <path d="M2.5 2.5V.5h7v7h-2M.5 2.5h7v7h-7z" /> : <rect x=".5" y=".5" width="9" height="9" />}
        </svg>
      </button>
      <button class={btn + " hover:bg-red-600! hover:text-white!"} title="Schließen" onClick={() => win.close()}>
        <svg width="10" height="10" viewBox="0 0 10 10"><path d="M0 0l10 10M10 0L0 10" stroke="currentColor" /></svg>
      </button>
    </div>
  );
}
