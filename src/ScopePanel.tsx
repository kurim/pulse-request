import { t } from "./i18n";
import Select from "./Select";
import { createSignal, For, Match, Show, Switch } from "solid-js";
import KvTable from "./KvTable";
import { AuthEditor, Script } from "./RequestPanel";
import { GLOBALS, nodeAt, openTab, renameItem, sendAt, updateScope, ws, type Path, type Reply } from "./store";
import type { Item } from "./types";

const TABS = ["Overview", "Authorization", "Scripts", "Variables", "Runs"] as const;
type Tab = (typeof TABS)[number];
const tabLabel = (x: Tab) => ({ Overview: t("Übersicht", "Overview"), Authorization: t("Autorisierung", "Authorization"), Scripts: t("Skripte", "Scripts"), Variables: t("Variablen", "Variables"), Runs: t("Läufe", "Runs") })[x];

const requestsIn = (items: Item[], base: Path): { path: Path; name: string }[] =>
  items.flatMap((it, i) => it.kind === "request" ? [{ path: [...base, i], name: it.name } as const] : requestsIn(it.items, [...base, i]));
const foldersIn = (items: Item[]): number => items.reduce((n, it) => n + (it.kind === "folder" ? 1 + foldersIn(it.items) : 0), 0);

/** Overview page of a collection (`path` = []) or folder. */
export default function ScopePanel(p: { path: Path }) {
  const [tab, setTab] = createSignal<Tab>("Overview");
  const node = () => nodeAt(p.path)!;
  const scope = () => node().scope;
  const upd = (fn: Parameters<typeof updateScope>[1]) => updateScope(p.path, fn);
  const items = () => { const n = node() as { items?: Item[] }; return n.items ?? ws.collection.items; };
  const reqs = () => requestsIn(items(), p.path);
  const dot = (t: Tab) =>
    t === "Authorization" ? !["inherit", "none"].includes(scope()?.auth.type)
    : t === "Scripts" ? !!(scope()?.pre_script.trim() || scope()?.post_script.trim())
    : t === "Variables" ? !!scope()?.variables.some((v) => v.enabled && v.key) : false;

  return (
    <div class="flex flex-col h-full min-h-0">
      <div class="flex gap-0.5 px-5 overflow-x-auto overflow-y-hidden border-b border-line">
        <For each={TABS}>{(id) =>
          <button class="h-[38px] px-3 border-b-2 -mb-px" classList={{ "border-emerald-500 text-white font-medium": tab() === id, "border-transparent text-mute hover:text-[#e8e5eb]": tab() !== id }}
            onClick={() => setTab(id)}>{tabLabel(id)}{dot(id) && <span class="ml-1 text-emerald-400 text-xs">●</span>}</button>}
        </For>
      </div>
      <div class="flex-1 min-h-0 overflow-auto">
        <Switch>
          <Match when={tab() === "Overview"}>
            <div class="p-6 max-w-3xl space-y-4">
              <input class="!text-2xl font-semibold w-full !bg-transparent !border-transparent hover:!border-zinc-700 focus:!border-emerald-500" value={node().name}
                onChange={(e) => renameItem(p.path, e.currentTarget.value || node().name)} />
              <div class="text-xs text-zinc-400 flex gap-4">
                <span>{reqs().length} Requests</span>
                <span>{foldersIn(items())} {t("Ordner", "folders")}</span>
                <Show when={!p.path.length}><span class="truncate">{ws.collection.name}</span></Show>
              </div>
              <label class="flex items-center gap-2 text-sm text-zinc-300">
                {t("Standard-Environment", "Default environment")}
                <Select class="min-w-44" value={scope().environment ?? ""} onChange={(v) => upd((s) => (s.environment = v || undefined))}
                  options={[["", t("– keine –", "– none –")], ...ws.environments.filter((e) => e.name !== GLOBALS).map((e) => [e.name, e.name] as [string, string])]} />
                <span class="text-xs text-zinc-500">{t("wird beim Arbeiten in dieser Collection automatisch aktiv", "becomes active automatically when working in this collection")}</span>
              </label>
              <textarea class="w-full h-48 text-sm" placeholder={t("Beschreibung hinzufügen, damit andere die Collection verstehen …", "Add a description so others understand the collection …")}
                value={scope().description} onInput={(e) => upd((s) => (s.description = e.currentTarget.value))} />
            </div>
          </Match>
          <Match when={tab() === "Authorization"}>
            <AuthEditor auth={scope().auth} set={(a) => upd((s) => (s.auth = a))} inherit={p.path.length > 0} inheritLabel={t("Von übergeordnetem Ordner/Collection erben", "Inherit from parent folder/collection")} />
            <p class="px-3 text-xs text-zinc-500">{t("Gilt für alle Requests darunter, die „erben“ wählen.", "Applies to all requests below that choose “inherit”.")}</p>
          </Match>
          <Match when={tab() === "Scripts"}>
            <div class="grid grid-rows-2 h-full">
              <div class="flex flex-col min-h-0">
                <div class="px-3 py-1 text-xs text-zinc-500">{t("Before request: läuft vor dem Skript jedes Requests darunter.", "Before request: runs before the script of every request below.")}</div>
                <div class="flex-1 min-h-0"><Script hint="" value={scope().pre_script} onChange={(v) => upd((s) => (s.pre_script = v))} /></div>
              </div>
              <div class="flex flex-col min-h-0 border-t border-zinc-800">
                <div class="px-3 py-1 text-xs text-zinc-500">{t("After response: läuft vor dem Skript des Requests.", "After response: runs before the request’s own script.")}</div>
                <div class="flex-1 min-h-0"><Script hint="" value={scope().post_script} onChange={(v) => upd((s) => (s.post_script = v))} /></div>
              </div>
            </div>
          </Match>
          <Match when={tab() === "Variables"}>
            <KvTable description rows={scope().variables} onChange={(rows) => upd((s) => (s.variables = rows))} />
            <p class="px-3 py-2 text-xs text-zinc-500">{t("Gelten für Requests darunter; die aktive Environment überschreibt sie, innere Ordner überschreiben äußere.", "Apply to requests below; the active environment overrides them, inner folders override outer ones.")}</p>
          </Match>
          <Match when={tab() === "Runs"}><Runs requests={reqs} /></Match>
        </Switch>
      </div>
    </div>
  );
}

type Row = { name: string; path: Path; iter?: number };

/** CSV (header row, `,` or `;`, "quoted" cells) or a JSON array of objects -> one record per iteration. */
export function parseData(text: string): Record<string, string>[] {
  const t = text.replace(/^\uFEFF/, "").trim();
  if (t.startsWith("[")) return (JSON.parse(t) as Record<string, unknown>[]).map((o) => Object.fromEntries(Object.entries(o).map(([k, v]) => [k, typeof v === "string" ? v : JSON.stringify(v)])));
  const sep = t.split("\n", 1)[0].includes(";") ? ";" : ",";
  const rows = t.split(/\r?\n/).filter(Boolean).map((l) => (l.match(new RegExp(`("([^"]|"")*"|[^${sep}]*)(${sep}|$)`, "g")) ?? []).map((c) => c.replace(new RegExp(`${sep}$`), "").replace(/^"|"$/g, "").replace(/""/g, '"')));
  const [head, ...rest] = rows;
  return rest.map((r) => Object.fromEntries(head.flatMap((h, i) => (h.trim() ? [[h.trim(), r[i] ?? ""]] : []))));
}

/** Runs all requests below this node one after another. */
function Runs(p: { requests: () => Row[] }) {
  const [running, setRunning] = createSignal(false);
  const [started, setStarted] = createSignal<Row[]>([]);
  const [iters, setIters] = createSignal(1);
  const [data, setData] = createSignal<Record<string, string>[]>([]);
  const [dataName, setDataName] = createSignal("");
  const [err, setErr] = createSignal("");
  const loadData = async (f?: File) => {
    try { if (!f) return; setData(parseData(await f.text())); setDataName(f.name); setErr(""); }
    catch (e) { setData([]); setDataName(""); setErr(`${t("Datendatei", "Data file")}: ${e}`); }
  };
  const count = () => (data().length || iters());
  // results are kept per iteration, since `replies` holds only the latest result of each request
  const [results, setResults] = createSignal<Record<string, Reply | undefined>>({});
  const run = async () => {
    setRunning(true);
    setStarted([]);
    setResults({});
    for (let i = 0; i < count(); i++) {
      for (const r of p.requests()) {
        const row = { ...r, iter: i + 1 };
        setStarted((s) => [...s, row]);
        const res = await sendAt(r.path, data()[i]);
        setResults((m) => ({ ...m, [`${r.path.join(".")}#${i}`]: res }));
      }
    }
    setRunning(false);
  };
  const reply = (r: Row) => results()[`${r.path.join(".")}#${(r.iter ?? 1) - 1}`];
  const tests = (r: Row) => { const x = reply(r); return x && "ok" in x ? x.ok.tests : []; };
  const all = () => started().flatMap(tests);
  const failedReqs = () => started().filter((r) => { const x = reply(r); return !!x && ("error" in x || x.ok.status >= 400 || tests(r).some((t) => !t.passed)); }).length;
  return (
    <div class="p-4 space-y-3">
      <div class="flex items-center gap-3 text-xs text-zinc-400">
        <label>{t("Iterationen", "Iterations")} <input type="number" min="1" class="w-16" value={count()} disabled={data().length > 0 || running()}
          onInput={(e) => setIters(Math.max(1, +e.currentTarget.value || 1))} /></label>
        <label class="underline cursor-pointer hover:text-white">{dataName() ? t(`Daten: ${dataName()} (${data().length} Zeilen)`, `Data: ${dataName()} (${data().length} rows)`) : t("Datendatei (CSV/JSON) …", "Data file (CSV/JSON) …")}
          <input type="file" accept=".csv,.json" class="hidden" onChange={(e) => loadData(e.currentTarget.files?.[0])} /></label>
        <Show when={dataName()}><button class="hover:text-white" onClick={() => (setData([]), setDataName(""))}>×</button></Show>
      </div>
      <Show when={err()}><p class="text-xs text-red-400">{err()}</p></Show>
      <button class="bg-emerald-600 hover:bg-[#8a74a0] disabled:opacity-50 text-white font-semibold rounded-lg px-4 py-1.5"
        disabled={running() || !p.requests().length} onClick={run}>
        {running() ? t("Läuft …", "Running …") : t(`Alle ${p.requests().length} Requests ausführen${count() > 1 ? ` × ${count()}` : ""}`, `Run all ${p.requests().length} requests${count() > 1 ? ` × ${count()}` : ""}`)}
      </button>
      <Show when={started().length > 0}>
        <p class="text-xs" classList={{ "text-zinc-400": !running() && failedReqs() === 0 }}>
          {t(`${started().length} Requests, ${failedReqs()} mit Fehlern · ${all().filter((x) => x.passed).length}/${all().length} Tests bestanden`, `${started().length} requests, ${failedReqs()} with errors · ${all().filter((x) => x.passed).length}/${all().length} tests passed`)}
        </p>
      </Show>
      <table class="w-full text-xs">
        <tbody>
          <For each={started()}>{(r) => (<>
            <tr class="border-t border-zinc-800 cursor-pointer hover:bg-zinc-800/60" onClick={() => openTab(r.path)}>
              <td class="py-1 pr-3">{r.name}{count() > 1 && <span class="text-zinc-500"> #{r.iter}</span>}</td>
              <Show when={reply(r)} fallback={<td class="text-zinc-500" colSpan={3}>…</td>}>{(rep) => (
                <Show when={"ok" in rep() ? (rep() as any).ok : undefined} fallback={<td class="text-red-400" colSpan={3}>{(rep() as any).error}</td>}>
                  {(ok) => (<>
                    <td class={ok().status < 400 ? "text-ok" : "text-red-400"}>{ok().status} {ok().status_text}</td>
                    <td class="text-zinc-400">{ok().tests.length > 0 && <span classList={{ "text-ok": ok().tests.every((t: { passed: boolean }) => t.passed), "text-red-400": ok().tests.some((t: { passed: boolean }) => !t.passed) }}>
                      {ok().tests.filter((t: { passed: boolean }) => t.passed).length}/{ok().tests.length} Tests</span>}</td>
                    <td class="text-zinc-400 text-right">{ok().time_ms} ms</td>
                  </>)}
                </Show>)}
              </Show>
            </tr>
            <For each={tests(r).filter((t) => !t.passed)}>{(t) =>
              <tr><td colSpan={4} class="pl-4 pb-1 text-red-400 font-mono">✗ {t.name}<span class="text-zinc-400"> – {t.error}</span></td></tr>}</For>
          </>)}
          </For>
        </tbody>
      </table>
      <p class="text-xs text-zinc-500">{t("Klick auf eine Zeile öffnet den Request mit der Antwort.", "Click a row to open the request with its response.")}</p>
    </div>
  );
}
