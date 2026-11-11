import { Index } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import type { KeyValue } from "./types";

const HEADERS = ["Accept", "Accept-Language", "Authorization", "Cache-Control", "Content-Type", "Cookie", "If-None-Match", "Origin", "Referer", "User-Agent", "X-Requested-With"];

export default function KvTable(p: {
  rows: KeyValue[];
  onChange: (rows: KeyValue[]) => void;
  suggestHeaders?: boolean;
  description?: boolean;
  /** Environment mode: per-row type (text / file path / secret). */
  kinds?: boolean;
  /** With `kinds`: offer only Text / Datei (form-data), no secrets. */
  noSecret?: boolean;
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
      <div class="grid gap-x-1 text-zinc-500 px-1" style={{ "grid-template-columns": cols(p.description, p.kinds) }}>
        <span /><span class="px-2">Key</span><span class="px-2">Value</span>
        {p.description && <span class="px-2">Description</span>}{p.kinds && <span class="px-2">Typ</span>}<span />
      </div>
      <Index each={[...p.rows, null]}>
        {(row, i) => { const r = () => row(); return (
          <div class="grid gap-x-1 items-center px-1 border-t border-zinc-800" style={{ "grid-template-columns": cols(p.description, p.kinds) }}>
            <input type="checkbox" class="!p-0 accent-emerald-500" checked={r()?.enabled ?? false} disabled={!r()}
              onChange={(e) => set(i, { enabled: e.currentTarget.checked })} />
            <input class={cell} list={p.suggestHeaders ? "hdrs" : undefined} value={r()?.key ?? ""} placeholder={r() ? "" : "Key"}
              onInput={(e) => set(i, { key: e.currentTarget.value })} />
            <div class="flex min-w-0">
              <input class={cell + " flex-1 min-w-0"} type={r()?.kind === "secret" ? "password" : "text"} autocomplete="off"
                value={r()?.value ?? ""} placeholder={r()?.kind === "file" ? "Pfad zur Datei (z. B. C:\\tmp\\key.pem)" : r() ? "" : "Value"}
                onInput={(e) => set(i, { value: e.currentTarget.value })} />
              {r()?.kind === "file" && <button class="px-2 text-zinc-400 hover:text-white" title="Datei auswählen"
                onClick={async () => { const f = await invoke<string | null>("pick_file"); if (f) set(i, { value: f }); }}>…</button>}
            </div>
            {p.description && <input class={cell} value={r()?.description ?? ""}
              onInput={(e) => set(i, { description: e.currentTarget.value })} />}
            {p.kinds && <select class={cell} disabled={!r()} value={r()?.kind ?? "text"}
              onChange={(e) => set(i, { kind: e.currentTarget.value as KeyValue["kind"] })}>
              <option value="text">Text</option><option value="file">Datei</option>{!p.noSecret && <option value="secret">Geheim</option>}
            </select>}
            <button class="text-zinc-500 hover:text-red-400 px-1" classList={{ invisible: !r() }}
              onClick={() => p.onChange(p.rows.filter((_, j) => j !== i))}>×</button>
          </div>
        ); }}
      </Index>
    </div>
  );
}
const cols = (d?: boolean, k?: boolean) => (d ? "20px 1fr 1fr 1fr" : "20px 1fr 2fr") + (k ? " 80px 20px" : " 20px");
