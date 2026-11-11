import { createSignal, onCleanup, onMount } from "solid-js";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { PhysicalSize } from "@tauri-apps/api/dpi";
import { invoke } from "@tauri-apps/api/core";

const KEY = "pulse.proxy";
const saved = () => { try { return localStorage.getItem(KEY) ?? ""; } catch { return ""; } };
/** Applies the stored proxy to the backend client; call once at startup. */
export const applyProxy = () => saved() && invoke("set_proxy", { url: saved() }).catch(() => {});

// Custom title bar (window has decorations: false). Dragging and double-click-to-maximize
// come from data-tauri-drag-region; resize borders, shadow and Windows snap stay native.
export default function TitleBar() {
  const win = getCurrentWindow();
  const [maxed, setMaxed] = createSignal(false);
  onMount(async () => {
    // Restore the last window size / maximized state, then keep it saved (shortcut: position is not stored).
    try {
      const w = JSON.parse(localStorage.getItem("pulse.window") ?? "null");
      if (w?.max) await win.maximize();
      else if (w?.w > 0 && w?.h > 0) await win.setSize(new PhysicalSize(w.w, w.h));
    } catch { /* keep default size */ }
    let timer: ReturnType<typeof setTimeout>;
    const sync = async () => {
      const max = await win.isMaximized();
      setMaxed(max);
      clearTimeout(timer);
      timer = setTimeout(async () => {
        try {
          const prev = JSON.parse(localStorage.getItem("pulse.window") ?? "{}");
          const { width: w, height: h } = max ? prev : await win.innerSize(); // maximized: keep the normal size for un-maximizing
          localStorage.setItem("pulse.window", JSON.stringify({ w, h, max }));
        } catch { /* ignore */ }
      }, 300);
    };
    sync();
    const un = await win.onResized(sync);
    onCleanup(un);
  });
  const [open, setOpen] = createSignal(false);
  const [err, setErr] = createSignal("");
  const setProxy = async (url: string) => {
    try { await invoke("set_proxy", { url }); localStorage.setItem(KEY, url); setErr(""); setOpen(false); }
    catch (e) { setErr(String(e)); }
  };
  const btn = "w-11 h-full grid place-items-center text-zinc-400 hover:bg-zinc-700 hover:text-zinc-100";
  return (
    <div data-tauri-drag-region class="h-8 shrink-0 flex items-center bg-zinc-950 select-none">
      <span data-tauri-drag-region class="flex-1 pl-3 text-xs text-zinc-400">PulseRequest</span>
      <div class="relative h-full">
        <button class="px-3 h-full text-xs text-zinc-400 hover:bg-zinc-700 hover:text-zinc-100" title="Proxy-Einstellung"
          classList={{ "text-emerald-400": !!saved() }} onClick={() => setOpen(!open())}>Proxy</button>
        {open() && <div class="absolute right-0 top-8 z-50 w-80 bg-zinc-900 border border-zinc-700 rounded p-3 space-y-2 text-xs">
          <input class="w-full" placeholder="http://proxy:8080 (leer = Systemeinstellung)" value={saved()}
            onKeyDown={(e) => e.key === "Enter" && setProxy(e.currentTarget.value)} onChange={(e) => setProxy(e.currentTarget.value)} />
          <p class="text-zinc-500">Enter übernimmt. Gilt für alle Requests; leert den Cookie-Jar.</p>
          {err() && <p class="text-red-400">{err()}</p>}
        </div>}
      </div>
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
