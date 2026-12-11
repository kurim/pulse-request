import { Index, Show } from "solid-js";
import CodeEditor from "./CodeEditor";
import { knownVars } from "./store";
import Select from "./Select";
import { Ico, P } from "./icons";
import { t } from "./i18n";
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
  /** Highlight {{variables}} in values (hover shows the resolved value). */
  vars?: boolean;
}) {
  const set = (i: number, patch: Partial<KeyValue>) => {
    const rows = p.rows.map((r) => ({ ...r }));
    if (i === rows.length) rows.push({ key: "", value: "", enabled: true });
    Object.assign(rows[i], patch);
    p.onChange(rows);
  };
  const cell = "w-full h-full !rounded-none !border-transparent !bg-transparent !px-0 focus:!border-transparent";
  return (
    <div class="m-4 border border-line rounded-xl overflow-hidden bg-[#1a1523] min-w-[520px]">
      <datalist id="hdrs">{HEADERS.map((h) => <option value={h} />)}</datalist>
      <div class="grid items-center h-[34px] bg-side text-mute text-xs font-medium border-b border-line" style={{ "grid-template-columns": cols(p.description, p.kinds) }}>
        <span /><span>Key</span><span>Value</span>
        {p.description && <span>{t("Beschreibung", "Description")}</span>}{p.kinds && <span>{t("Typ", "Type")}</span>}<span />
      </div>
      <Index each={[...p.rows, null]}>
        {(row, i) => { const r = () => row(); return (
          <div class="grid items-center h-10 border-b border-line last:border-b-0 hover:bg-[#1f1929]" style={{ "grid-template-columns": cols(p.description, p.kinds) }}>
            <input type="checkbox" class="!p-0 !w-[15px] !h-[15px] mx-auto" checked={r()?.enabled ?? false} disabled={!r()}
              onChange={(e) => set(i, { enabled: e.currentTarget.checked })} />
            <input class={cell + " mono text-[12.5px]"} list={p.suggestHeaders ? "hdrs" : undefined} value={r()?.key ?? ""} placeholder={r() ? "" : "Key"}
              onInput={(e) => set(i, { key: e.currentTarget.value })} />
            <div class="flex min-w-0">
              <Show when={p.vars && (!r() || !r()!.kind || r()!.kind === "text")} fallback={
                <input class={cell + " flex-1 min-w-0 mono text-[12.5px]"} type={r()?.kind === "secret" ? "password" : "text"} autocomplete="off"
                  value={r()?.value ?? ""} placeholder={r()?.kind === "file" ? t("Pfad zur Datei (z. B. C:\\tmp\\key.pem)", "File path (e.g. C:\\tmp\\key.pem)") : r() ? "" : "Value"}
                  onInput={(e) => set(i, { value: e.currentTarget.value })} />}>
                <div class="flex-1 min-w-0 h-full flex items-center [&>div]:!h-auto [&_.cm-editor]:!h-auto">
                  <CodeEditor singleLine value={r()?.value ?? ""} vars={knownVars} placeholder={r() ? "" : "Value"} onChange={(v) => set(i, { value: v })} />
                </div>
              </Show>
              {r()?.kind === "file" && <button class="px-2 text-mute hover:text-white" title={t("Datei auswählen", "Choose file")}
                onClick={async () => { const f = await invoke<string | null>("pick_file"); if (f) set(i, { value: f }); }}>…</button>}
            </div>
            {p.description && <input class={cell} value={r()?.description ?? ""}
              onInput={(e) => set(i, { description: e.currentTarget.value })} />}
            {p.kinds && <Select class="w-24 !h-7 !rounded-[7px]" disabled={!r()} value={r()?.kind ?? "text"}
              options={[["text", "Text"], ["file", t("Datei", "File")], ...(p.noSecret ? [] : [["secret", t("Geheim", "Secret")] as [string, string]])]}
              onChange={(v) => set(i, { kind: v as KeyValue["kind"] })} />}
            <button class="w-7 h-7 mx-auto grid place-items-center rounded-[7px] text-mute hover:bg-[#2f2640] hover:text-[#e8e5eb]" classList={{ invisible: !r() }} title={t("Zeile entfernen", "Remove row")}
              onClick={() => p.onChange(p.rows.filter((_, j) => j !== i))}><Ico d={P.x} size={13} sw={2} /></button>
          </div>
        ); }}
      </Index>
    </div>
  );
}
const cols = (d?: boolean, k?: boolean) => (d ? "44px minmax(0,1fr) minmax(0,1fr) minmax(0,1fr)" : "44px minmax(0,1fr) minmax(0,2fr)") + (k ? " 110px 40px" : " 40px");
