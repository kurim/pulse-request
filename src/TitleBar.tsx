import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { PhysicalSize } from "@tauri-apps/api/dpi";
import { invoke } from "@tauri-apps/api/core";
import { addEnv, envName, GLOBALS, setEditEnvName, setEditingEnvs, setEnvName, ws } from "./store";
import { Popup, placeBelow, popupItem } from "./Select";
import { Ico, P } from "./icons";
import { t } from "./i18n";
import { setChangelogOpen } from "./Changelog";
import { availableVersion, updateState } from "./Updater";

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
  const [envMenu, setEnvMenu] = createSignal<ReturnType<typeof placeBelow> | null>(null);
  const pick = (f: () => void) => () => { setEnvMenu(null); f(); };
  const [err, setErr] = createSignal("");
  const setProxy = async (url: string) => {
    try { await invoke("set_proxy", { url }); localStorage.setItem(KEY, url); setErr(""); setOpen(false); }
    catch (e) { setErr(String(e)); }
  };
  const btn = "w-8 h-[30px] grid place-items-center rounded-[7px] text-mute hover:bg-[#2f2640] hover:text-[#e8e5eb]";
  return (
    <div class="flex items-center gap-1.5 pb-[5px] shrink-0 select-none">
      <Show when={updateState() === "available"}>
        <button class="h-[30px] px-2.5 rounded-lg bg-[#796487] hover:bg-[#8a74a0] text-white text-xs font-semibold whitespace-nowrap" title={t("Update verfügbar", "Update available")} onClick={() => setChangelogOpen(true)}>
          {t("Update", "Update")} {availableVersion()}
        </button>
      </Show>
      <button class="flex items-center gap-2 h-[30px] px-2.5 rounded-lg bg-card border border-zinc-800 hover:bg-[#262033]" title={t("Umgebung wählen", "Select environment")}
        onClick={(e) => setEnvMenu(placeBelow(e.currentTarget))}>
        <span class="w-[7px] h-[7px] rounded-full" classList={{ "bg-ok": !!envName(), "bg-zinc-600": !envName() }} />
        <span class="max-w-36 truncate">{envName() || t("Keine Umgebung", "No environment")}</span>
        <Ico d={P.down} size={13} class="text-mute" />
      </button>
      <Show when={envMenu()}>{(a) => (
        <Popup at={{ ...a(), x: Math.min(a().x, innerWidth - 232), w: 220 }} onClose={() => setEnvMenu(null)}>
          <button class={popupItem} onClick={pick(() => setEnvName(""))}><span class="text-mute">{t("Keine Umgebung", "No environment")}</span><Ico d={P.check} size={14} sw={2.2} class={`text-[#b9a6d1] ${envName() ? "opacity-0" : ""}`} /></button>
          <For each={ws.environments}>{(e) => (
            <button class={popupItem} onClick={pick(() => setEnvName(e.name))}><span class="truncate">{e.name === GLOBALS ? "Globals" : e.name}</span>
              <Ico d={P.check} size={14} sw={2.2} class={`text-[#b9a6d1] ${envName() === e.name ? "" : "opacity-0"}`} /></button>)}</For>
          <div class="h-px my-1 bg-edge" />
          <button class={popupItem} onClick={pick(() => { const n = addEnv(); setEnvName(n); setEditEnvName(n); setEditingEnvs(true); })}><span>{t("Hinzufügen …", "Add …")}</span><Ico d={P.plus} size={14} sw={2} class="text-mute" /></button>
          <button class={popupItem} onClick={pick(() => { setEditEnvName(""); setEditingEnvs(true); })}><span>{t("Bearbeiten …", "Edit …")}</span><Ico d={P.gear} size={14} class="text-mute" /></button>
        </Popup>)}</Show>
      <div class="relative">
        <button class="h-[30px] px-2.5 rounded-lg text-zinc-400 hover:bg-[#262033]" title={t("Proxy-Einstellung", "Proxy setting")}
          classList={{ "text-emerald-400!": !!saved() }} onClick={() => setOpen(!open())}>Proxy</button>
        {open() && <div class="absolute right-0 top-9 z-50 w-80 bg-pop border border-edge rounded-xl p-3 space-y-2 text-xs shadow-2xl">
          <input class="w-full" placeholder={t("http://proxy:8080 (leer = Systemeinstellung)", "http://proxy:8080 (empty = system setting)")} value={saved()}
            onKeyDown={(e) => e.key === "Enter" && setProxy(e.currentTarget.value)} onChange={(e) => setProxy(e.currentTarget.value)} />
          <p class="text-mute">{t("Enter übernimmt. Gilt für alle Requests; leert den Cookie-Jar.", "Enter applies. Affects all requests; clears the cookie jar.")}</p>
          {err() && <p class="text-red-400">{err()}</p>}
        </div>}
      </div>
      <button class={btn} title={t("Minimieren", "Minimize")} onClick={() => win.minimize()}>
        <svg width="10" height="10" viewBox="0 0 10 10"><path d="M0 5h10" stroke="currentColor" /></svg>
      </button>
      <button class={btn} title={maxed() ? t("Wiederherstellen", "Restore") : t("Maximieren", "Maximize")} onClick={() => win.toggleMaximize()}>
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor">
          {maxed() ? <path d="M2.5 2.5V.5h7v7h-2M.5 2.5h7v7h-7z" /> : <rect x=".5" y=".5" width="9" height="9" />}
        </svg>
      </button>
      <button class={btn + " hover:bg-[#ff7a7a22]! hover:text-[#ff9a9a]!"} title={t("Schließen", "Close")} onClick={() => win.close()}>
        <svg width="10" height="10" viewBox="0 0 10 10"><path d="M0 0l10 10M10 0L0 10" stroke="currentColor" /></svg>
      </button>
    </div>
  );
}
