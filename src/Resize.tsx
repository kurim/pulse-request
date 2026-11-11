import { createSignal } from "solid-js";

/** Signal backed by localStorage so sizes and open/closed state survive restarts. */
export function persisted<T>(k: string, d: T) {
  let v = d;
  try { const s = localStorage.getItem(k); if (s) v = JSON.parse(s); } catch { /* use default */ }
  const [get, set] = createSignal<T>(v);
  return [get, (n: T) => { set(() => n); try { localStorage.setItem(k, JSON.stringify(n)); } catch { /* ignore */ } }] as const;
}

/** Thin drag handle; reports the pixel delta along its axis while dragging. */
export function Splitter(p: { dir: "x" | "y"; onDrag: (delta: number) => void; class?: string }) {
  let last = 0;
  const pos = (e: PointerEvent) => (p.dir === "x" ? e.clientX : e.clientY);
  return (
    <div class={`shrink-0 z-10 bg-transparent hover:bg-emerald-500/60 active:bg-emerald-500/60 ${p.dir === "x" ? "w-1 cursor-col-resize" : "h-1 cursor-row-resize"} ${p.class ?? ""}`}
      onPointerDown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); last = pos(e); }}
      onPointerMove={(e) => { if (!e.currentTarget.hasPointerCapture(e.pointerId)) return; p.onDrag(pos(e) - last); last = pos(e); }} />
  );
}

export const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
