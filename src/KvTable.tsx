import { Index } from "solid-js";
import type { KeyValue } from "./types";

const HEADERS = ["Accept", "Accept-Language", "Authorization", "Cache-Control", "Content-Type", "Cookie", "If-None-Match", "Origin", "Referer", "User-Agent", "X-Requested-With"];

export default function KvTable(p: {
  rows: KeyValue[];
  onChange: (rows: KeyValue[]) => void;
  suggestHeaders?: boolean;
  description?: boolean;
}) {
  const set = (i: number, patch: Partial<KeyValue>) => {
    const rows = p.rows.map((r) => ({ ...r }));
    if (i === rows.length) rows.push({ key: "", value: "", enabled: true });
    Object.assign(rows[i], patch);
    p.onChange(rows);
  };
  const cell = "w-full !border-transparent !bg-transparent hover:!border-zinc-700 focus:!border-emerald-500";
  return (
    <div class="text-xs">
      <datalist id="hdrs">{HEADERS.map((h) => <option value={h} />)}</datalist>
      <div class="grid gap-x-1 text-zinc-500 px-1" style={{ "grid-template-columns": cols(p.description) }}>
        <span /><span class="px-2">Key</span><span class="px-2">Value</span>
        {p.description && <span class="px-2">Description</span>}<span />
      </div>
      <Index each={[...p.rows, null]}>
        {(row, i) => { const r = () => row(); return (
          <div class="grid gap-x-1 items-center px-1 border-t border-zinc-800" style={{ "grid-template-columns": cols(p.description) }}>
            <input type="checkbox" class="!p-0 accent-emerald-500" checked={r()?.enabled ?? false} disabled={!r()}
              onChange={(e) => set(i, { enabled: e.currentTarget.checked })} />
            <input class={cell} list={p.suggestHeaders ? "hdrs" : undefined} value={r()?.key ?? ""} placeholder={r() ? "" : "Key"}
              onInput={(e) => set(i, { key: e.currentTarget.value })} />
            <input class={cell} value={r()?.value ?? ""} placeholder={r() ? "" : "Value"}
              onInput={(e) => set(i, { value: e.currentTarget.value })} />
            {p.description && <input class={cell} value={r()?.description ?? ""}
              onInput={(e) => set(i, { description: e.currentTarget.value })} />}
            <button class="text-zinc-500 hover:text-red-400 px-1" classList={{ invisible: !r() }}
              onClick={() => p.onChange(p.rows.filter((_, j) => j !== i))}>×</button>
          </div>
        ); }}
      </Index>
    </div>
  );
}
const cols = (d?: boolean) => (d ? "20px 1fr 1fr 1fr 20px" : "20px 1fr 2fr 20px");
