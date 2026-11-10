import { createSignal, For, Match, Show, Switch } from "solid-js";
import KvTable from "./KvTable";
import { AuthEditor, Script } from "./RequestPanel";
import { GLOBALS, nodeAt, openTab, renameItem, replies, sendAt, setReplies, updateScope, ws, type Path } from "./store";
import type { Item } from "./types";

const TABS = ["Overview", "Authorization", "Scripts", "Variables", "Runs"] as const;
type Tab = (typeof TABS)[number];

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
      <div class="flex gap-4 px-3 border-b border-zinc-800">
        <For each={TABS}>{(t) =>
          <button class="py-2 border-b-2 -mb-px" classList={{ "border-emerald-500 text-white": tab() === t, "border-transparent text-zinc-400 hover:text-zinc-200": tab() !== t }}
            onClick={() => setTab(t)}>{t}{dot(t) && <span class="ml-1 text-emerald-400 text-xs">●</span>}</button>}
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
                <span>{foldersIn(items())} Ordner</span>
                <Show when={!p.path.length}><span class="truncate">{ws.collection.name}</span></Show>
              </div>
              <label class="flex items-center gap-2 text-sm text-zinc-300">
                Standard-Environment
                <select value={scope().environment ?? ""} onChange={(e) => upd((s) => (s.environment = e.currentTarget.value || undefined))}>
                  <option value="">– keine –</option>
                  <For each={ws.environments.filter((e) => e.name !== GLOBALS)}>{(e) => <option value={e.name}>{e.name}</option>}</For>
                </select>
                <span class="text-xs text-zinc-500">wird beim Arbeiten in dieser Collection automatisch aktiv</span>
              </label>
              <textarea class="w-full h-48 text-sm" placeholder="Beschreibung hinzufügen, damit andere die Collection verstehen …"
                value={scope().description} onInput={(e) => upd((s) => (s.description = e.currentTarget.value))} />
            </div>
          </Match>
          <Match when={tab() === "Authorization"}>
            <AuthEditor auth={scope().auth} set={(a) => upd((s) => (s.auth = a))} inherit={p.path.length > 0} inheritLabel="Von übergeordnetem Ordner/Collection erben" />
            <p class="px-3 text-xs text-zinc-500">Gilt für alle Requests darunter, die „erben“ wählen.</p>
          </Match>
          <Match when={tab() === "Scripts"}>
            <div class="grid grid-rows-2 h-full">
              <div class="flex flex-col min-h-0">
                <div class="px-3 py-1 text-xs text-zinc-500">Pre-request: läuft vor dem Skript jedes Requests darunter.</div>
                <div class="flex-1 min-h-0"><Script hint="" value={scope().pre_script} onChange={(v) => upd((s) => (s.pre_script = v))} /></div>
              </div>
              <div class="flex flex-col min-h-0 border-t border-zinc-800">
                <div class="px-3 py-1 text-xs text-zinc-500">After-response: läuft vor dem Skript des Requests.</div>
                <div class="flex-1 min-h-0"><Script hint="" value={scope().post_script} onChange={(v) => upd((s) => (s.post_script = v))} /></div>
              </div>
            </div>
          </Match>
          <Match when={tab() === "Variables"}>
            <KvTable description rows={scope().variables} onChange={(rows) => upd((s) => (s.variables = rows))} />
            <p class="px-3 py-2 text-xs text-zinc-500">Gelten für Requests darunter; die aktive Environment überschreibt sie, innere Ordner überschreiben äußere.</p>
          </Match>
          <Match when={tab() === "Runs"}><Runs requests={reqs} /></Match>
        </Switch>
      </div>
    </div>
  );
}

type Row = { name: string; path: Path };

/** Runs all requests below this node one after another. */
function Runs(p: { requests: () => Row[] }) {
  const [running, setRunning] = createSignal(false);
  const [started, setStarted] = createSignal<Row[]>([]);
  const run = async () => {
    setRunning(true);
    setStarted([]);
    for (const r of p.requests()) {
      setReplies(r.path.join("."), undefined as never); // drop the previous run's result
      setStarted((s) => [...s, r]);
      await sendAt(r.path); // result lands in `replies`
    }
    setRunning(false);
  };
  const reply = (r: Row) => replies[r.path.join(".")];
  const tests = (r: Row) => { const x = reply(r); return x && "ok" in x ? x.ok.tests : []; };
  const all = () => started().flatMap(tests);
  const failedReqs = () => started().filter((r) => { const x = reply(r); return !!x && ("error" in x || x.ok.status >= 400 || tests(r).some((t) => !t.passed)); }).length;
  return (
    <div class="p-4 space-y-3">
      <button class="bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white font-semibold rounded px-4 py-1.5"
        disabled={running() || !p.requests().length} onClick={run}>
        {running() ? "Läuft …" : `Alle ${p.requests().length} Requests ausführen`}
      </button>
      <Show when={started().length > 0}>
        <p class="text-xs" classList={{ "text-zinc-400": !running() && failedReqs() === 0 }}>
          {started().length} Requests, {failedReqs()} mit Fehlern · {all().filter((t) => t.passed).length}/{all().length} Tests bestanden
        </p>
      </Show>
      <table class="w-full text-xs">
        <tbody>
          <For each={started()}>{(r) => (<>
            <tr class="border-t border-zinc-800 cursor-pointer hover:bg-zinc-800/60" onClick={() => openTab(r.path)}>
              <td class="py-1 pr-3">{r.name}</td>
              <Show when={reply(r)} fallback={<td class="text-zinc-500" colSpan={3}>…</td>}>{(rep) => (
                <Show when={"ok" in rep() ? (rep() as any).ok : undefined} fallback={<td class="text-red-400" colSpan={3}>{(rep() as any).error}</td>}>
                  {(ok) => (<>
                    <td class={ok().status < 400 ? "text-emerald-400" : "text-red-400"}>{ok().status} {ok().status_text}</td>
                    <td class="text-zinc-400">{ok().tests.length > 0 && <span classList={{ "text-emerald-400": ok().tests.every((t: { passed: boolean }) => t.passed), "text-red-400": ok().tests.some((t: { passed: boolean }) => !t.passed) }}>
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
      <p class="text-xs text-zinc-500">Klick auf eine Zeile öffnet den Request mit der Antwort.</p>
    </div>
  );
}
