import { createSignal, For, Show, type JSX } from "solid-js";
import { Ico, P } from "./icons";

/** Popup list in the app style (the native <select> popup can't be themed in WebView2). */
export function Popup(p: { at: { x: number; y: number; w: number }; onClose: () => void; children: JSX.Element; class?: string }) {
  return (<>
    <div class="fixed inset-0 z-40" onClick={p.onClose} onContextMenu={(e) => { e.preventDefault(); p.onClose(); }} />
    <div class={`fixed z-50 p-1.5 flex flex-col gap-px overflow-auto bg-pop border border-edge rounded-xl shadow-2xl ${p.class ?? ""}`}
      style={{ left: `${p.at.x}px`, top: `${p.at.y}px`, "min-width": `${p.at.w}px`, "max-height": `${Math.max(120, innerHeight - p.at.y - 12)}px` }}>{p.children}</div>
  </>);
}
export const popupItem = "flex items-center justify-between gap-3 h-[30px] px-2.5 rounded-[7px] text-left whitespace-nowrap hover:bg-[#352b42]";
export const placeBelow = (el: HTMLElement) => { const r = el.getBoundingClientRect(); return { x: r.left, y: r.bottom + 4, w: r.width }; };

export default function Select(p: { value: string; options: [string, string][]; onChange: (v: string) => void; class?: string; disabled?: boolean }) {
  const [at, setAt] = createSignal<ReturnType<typeof placeBelow> | null>(null);
  return (<>
    <button type="button" disabled={p.disabled} onClick={(e) => setAt(placeBelow(e.currentTarget))}
      class={`flex items-center justify-between gap-2 h-8 px-2.5 rounded-lg bg-pop border border-edge hover:border-[#4a3d58] text-left disabled:opacity-50 ${p.class ?? ""}`}>
      <span class="truncate">{p.options.find((o) => o[0] === p.value)?.[1] ?? ""}</span><Ico d={P.down} size={13} sw={2} class="text-mute shrink-0" />
    </button>
    <Show when={at()}>{(a) => (
      <Popup at={a()} onClose={() => setAt(null)}>
        <For each={p.options}>{([v, label]) => (
          <button class={popupItem} classList={{ "bg-[#352b42]": v === p.value }} onClick={() => { setAt(null); p.onChange(v); }}>
            {label}<Ico d={P.check} size={14} sw={2.2} class={`text-[#b9a6d1] ${v === p.value ? "" : "opacity-0"}`} />
          </button>)}</For>
      </Popup>)}</Show>
  </>);
}
