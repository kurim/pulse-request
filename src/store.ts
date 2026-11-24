import { createEffect, createRoot, createSignal, on } from "solid-js";
import { createStore, produce, reconcile, unwrap } from "solid-js/store";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Auth, Collection, Environment, Item, KeyValue, Request, Scope, SendResult, Workspace } from "./types";
import { emptyScope, newRequest } from "./types";
import { t } from "./i18n";
import { persisted } from "./Resize";

export type Path = number[];
export type Reply = { ok: SendResult } | { error: string };

export const [ws, setWs] = createStore<{ collection: Collection; environments: Environment[] }>({
  collection: { name: "", items: [], scope: emptyScope() },
  environments: [],
});

export const [workspacePath, setWorkspacePath] = createSignal("");
export const [loaded, setLoaded] = createSignal(false);
export const [loadError, setLoadError] = createSignal("");
/** Password state of the workspace; `vaultPrompt` is set while the password dialog is shown. */
export const [vault, setVault] = createSignal("unlocked");
/** "keychain" (default), "password" or "none"; read when Settings opens. */
export const [vaultMode, setVaultMode] = createSignal("none");
export const [vaultPrompt, setVaultPrompt] = createSignal("");
/** `selected` is the active tab; `tabs` are the open request paths. */
export const [selected, setSelected] = createSignal<Path | null>(null);
export const [tabs, setTabs] = createSignal<Path[]>([]);
/** Setting: reopen the tabs of the last session on startup (the tab list itself is always saved). */
export const [restoreTabs, setRestoreTabs] = persisted("pulse.restoreTabs", true);

// Proxy: the URL is stored raw under "pulse.proxy" (kept from older versions); "on" decides whether it is used (off = system setting).
const readUrl = () => { try { return localStorage.getItem("pulse.proxy") ?? ""; } catch { return ""; } };
export const [proxyUrl, setProxyUrlRaw] = createSignal(readUrl());
export const [proxyOn, setProxyOnRaw] = persisted("pulse.proxyOn", true);
export const proxyActive = () => proxyOn() && !!proxyUrl();
/** Applies the effective proxy to the backend client; throws on an invalid URL and then leaves the stored state unchanged. */
export async function setProxy(url: string, on: boolean) {
  await invoke("set_proxy", { url: on ? url : "" });
  try { localStorage.setItem("pulse.proxy", url); } catch { /* ignore */ }
  setProxyUrlRaw(url); setProxyOnRaw(on);
}
export const applyProxy = () => proxyActive() && invoke("set_proxy", { url: proxyUrl() }).catch(() => {});
const [savedTabs, saveTabs] = persisted<{ tabs: Path[]; selected: Path | null }>("pulse.tabs", { tabs: [], selected: null });
export const [envName, setEnvNameRaw] = createSignal(localStorage.getItem("pulse.env") ?? "");
/** In-app confirmation (native confirm() is unreliable in the Tauri webview). */
export const [confirmReq, setConfirmReq] = createSignal<{ msg: string; ok: (checked?: boolean) => void; no?: () => void; label?: string; check?: string } | null>(null);
/** Environments for which the user ticked "don't ask again" for files outside the workspace folder. */
export const [outsideOk, setOutsideOk] = persisted<string[]>("pulse.outsideOk", []);
/** Password dialog for encrypted exports/imports; `ok` may throw to show the error and keep the dialog open. */
export const [passReq, setPassReq] = createSignal<{ msg: string; repeat: boolean; ok: (pw: string) => Promise<void> } | null>(null);
export const askPassword = (msg: string, repeat: boolean, ok: (pw: string) => Promise<void>) => setPassReq({ msg, repeat, ok });
export const askConfirm = (msg: string, ok: () => void) => setConfirmReq({ msg, ok });
/** Environment the editor should open on (set by the sidebar context menu). */
export const [editEnvName, setEditEnvName] = createSignal("");
export const [editingEnvs, setEditingEnvs] = createSignal(false);
export const [replies, setReplies] = createStore<Record<string, Reply>>({});
export const [sending, setSending] = createStore<Record<string, string>>({}); // key -> request id

/** Console entries (newest last): one per sent request, with script output. */
export interface ConsoleEntry { id: number; time: string; name: string; method: string; url: string; res?: SendResult; error?: string }
export const [consoleLog, setConsoleLog] = createSignal<ConsoleEntry[]>([]);
let entryId = 0;
const logEntry = (e: Omit<ConsoleEntry, "id" | "time">) =>
  setConsoleLog((l) => [...l.slice(-199), { ...e, id: ++entryId, time: new Date().toLocaleTimeString() }]);

export const key = (p: Path) => p.join(".");
export const setEnvName = (n: string) => {
  setEnvNameRaw(n);
  localStorage.setItem("pulse.env", n);
};

export function itemAt(p: Path, items: Item[] = ws.collection.items): Item | undefined {
  let list = items;
  let it: Item | undefined;
  for (const i of p) {
    it = list[i];
    if (!it) return undefined;
    list = it.kind === "folder" ? it.items : [];
  }
  return it;
}

export const currentRequest = (): (Request & { kind: "request" }) | undefined => {
  const p = selected();
  const it = p && itemAt(p);
  return it && it.kind === "request" ? it : undefined;
};

/** Collection (path `[]`) or folder: the nodes that carry a `scope`. */
export type ScopeNode = { name: string; scope: Scope };
export const nodeAt = (p: Path, root: Collection = ws.collection): ScopeNode | undefined => {
  if (!p.length) return root;
  const it = itemAt(p, root.items);
  return it?.kind === "folder" ? it : undefined;
};

export const currentNode = () => {
  const p = selected();
  return p ? nodeAt(p) : undefined;
};

/** Scopes above (and excluding) a request path, outermost first. */
export const scopesFor = (p: Path): Scope[] =>
  Array.from({ length: p.length }, (_, n) => nodeAt(p.slice(0, n))?.scope).filter((s): s is Scope => !!s);

/** Nearest collection/folder above (or at) `p` that is bound to an existing environment. */
export const boundEnv = (p: Path | null): { owner: string; env: string } | undefined => {
  for (let n = p?.length ?? -1; n >= 0; n--) {
    const env = nodeAt(p!.slice(0, n))?.scope?.environment;
    if (env && ws.environments.some((e) => e.name === env)) return { owner: key(p!.slice(0, n)) || "root", env };
  }
};

/** Reserved environment name holding pm.globals; hidden from the environment picker. */
export const GLOBALS = "Globals";
/** Adds an empty environment and returns its name. */
export function addEnv() {
  const name = `Env ${ws.environments.length + 1}`;
  setWs("environments", produce((l) => { l.push({ name, variables: [] }); }));
  return name;
}
export const activeEnv = () => ws.environments.find((e) => e.name === envName());
export const knownVars = () => {
  const p = selected();
  const inherited = (p ? scopesFor(p) : []).flatMap((s) => s.variables);
  return new Set([...inherited, ...(activeEnv()?.variables ?? [])].filter((v) => v.enabled).map((v) => v.key));
};

/** Value and origin of a {{variable}} as the backend would resolve it (environment > nearest scope > globals). */
export const varInfo = (name: string): { value: string; source: string; secret: boolean } | undefined => {
  const p = selected();
  const find = (rows: KeyValue[]) => rows.find((v) => v.enabled && v.key === name);
  const hit = (v: KeyValue | undefined, source: string) => v && { value: v.value, source, secret: v.kind === "secret" };
  const e = activeEnv();
  return (e && hit(find(e.variables), `Environment: ${e.name}`))
    || (p && scopesFor(p).reverse().map((s) => hit(find(s.variables), "Collection/Folder")).find(Boolean))
    || hit(find(ws.environments.find((x) => x.name === GLOBALS)?.variables ?? []), "Globals")
    || undefined;
};

/** Overrides a variable by hand: same place `varInfo` finds it, else a new row in the active environment. */
export function setVar(name: string, value: string) {
  const p = selected();
  const on = (rows: KeyValue[]) => { const r = rows.find((v) => v.enabled && v.key === name); if (r) r.value = value; return !!r; };
  const env = (n: string | undefined) => { let ok = false; setWs("environments", produce((l) => { ok = on(l.find((e) => e.name === n)?.variables ?? []); })); return ok; };
  if (env(envName())) return;
  for (let n = (p?.length ?? 0) - 1; n >= 0; n--) {
    let ok = false;
    updateScope(p!.slice(0, n), (s) => { ok = on(s.variables); });
    if (ok) return;
  }
  if (env(GLOBALS)) return;
  setWs("environments", produce((l) => l.find((e) => e.name === envName())?.variables.push({ key: name, value, enabled: true })));
}

/** Keeps collection/folder bindings valid when an environment is renamed. */
export function renameEnvBinding(from: string, to: string) {
  const walk = (node: { scope: Scope; items?: Item[] }) => {
    if (node.scope?.environment === from) node.scope.environment = to;
    node.items?.forEach((i) => i.kind === "folder" && walk(i));
  };
  setWs("collection", produce(walk));
}

export function updateScope(p: Path, fn: (s: Scope) => void) {
  setWs("collection", produce((c) => {
    const n = nodeAt(p, c);
    if (!n) return;
    n.scope ??= emptyScope(); // folders from old bundles may lack it
    fn(n.scope);
  }));
}

export function updateRequest(fn: (r: Request) => void) {
  const p = selected();
  if (!p) return;
  setWs(
    "collection",
    produce((c) => {
      const it = itemAt(p, c.items);
      if (it?.kind === "request") fn(it);
    }),
  );
  markDirty(p);
}

/** Structural edit (add/rename/delete); clears cached responses since paths shift. */
export function editTree(fn: (items: Item[]) => void) {
  setWs("collection", "items", produce(fn));
  markDirty(); // e.g. reordering requests with equal names is invisible to the name digest
  setReplies(reconcile({}));
  setMulti([]);
}

export function openTab(p: Path) {
  if (!tabs().some((t) => key(t) === key(p))) setTabs([...tabs(), p]);
  setSelected(p);
}

export function closeTab(p: Path) {
  const list = tabs();
  const i = list.findIndex((t) => key(t) === key(p));
  if (i < 0) return;
  const rest = list.filter((_, j) => j !== i);
  setTabs(rest);
  if (selected() && key(selected()!) === key(p)) setSelected(rest[Math.min(i, rest.length - 1)] ?? null);
}

export function addItem(folder: Path | null, item: Item) {
  editTree((root) => {
    const list = folder ? (itemAt(folder, root) as Extract<Item, { kind: "folder" }>).items : root;
    list.push(item);
  });
  if (item.kind === "request") openTab([...(folder ?? []), (folder ? (itemAt(folder) as any).items : ws.collection.items).length - 1]);
}

export function removeItem(p: Path) {
  editTree((root) => {
    const parent = p.length > 1 ? (itemAt(p.slice(0, -1), root) as Extract<Item, { kind: "folder" }>).items : root;
    parent.splice(p[p.length - 1], 1);
  });
  // Paths below the removed item vanish; later siblings (and their children) shift down by one.
  const d = p.length - 1;
  const remap = (t: Path): Path | null => {
    if (t.length < p.length || p.slice(0, d).some((x, i) => x !== t[i])) return t;
    if (t[d] === p[d]) return null;
    return t[d] > p[d] ? t.map((x, i) => (i === d ? x - 1 : x)) : t;
  };
  const sel = selected();
  const rest = tabs().map(remap).filter((t): t is Path => !!t);
  setTabs(rest);
  setSelected((sel && remap(sel)) ?? rest[rest.length - 1] ?? null);
}

/** Insert a deep copy ("<name> Copy") right after the original and open it if it is a request. */
export function duplicateItem(p: Path) {
  if (!p.length) return;
  const d = p.length - 1, at = p[d] + 1;
  editTree((root) => {
    const list = p.length > 1 ? (itemAt(p.slice(0, -1), root) as Extract<Item, { kind: "folder" }>).items : root;
    const copy: Item = structuredClone(unwrap(list[p[d]]));
    copy.name += " Copy";
    list.splice(at, 0, copy);
  });
  // Later siblings (and their children) shift up by one.
  const remap = (t: Path): Path => (t.length > d && p.slice(0, d).every((x, i) => x === t[i]) && t[d] >= at ? t.map((x, i) => (i === d ? x + 1 : x)) : t);
  setTabs(tabs().map(remap));
  const sel = selected();
  if (sel) setSelected(remap(sel));
  if (itemAt([...p.slice(0, d), at])?.kind === "request") openTab([...p.slice(0, d), at]);
}

export type DropPos = "before" | "after" | "into";
export const [dragging, setDragging] = createSignal<Path | null>(null);
export const [dropTarget, setDropTarget] = createSignal<{ path: Path; pos: DropPos } | null>(null);

const isPrefix = (a: Path, b: Path) => a.length <= b.length && a.every((x, i) => x === b[i]);

/** Moves the item at `from` next to (or into) the item at `target`; open tabs follow the moved items. */
export function moveItem(from: Path, target: Path | null, pos: DropPos): Map<string, Path> | null {
  const parent = !target ? [] : pos === "into" ? target : target.slice(0, -1);
  if (isPrefix(from, parent)) return null; // not into itself or its own subtree
  const apply = (root: any[], child: (n: any) => any[]) => {
    const down = (p: Path) => p.reduce((l, i) => child(l[i]), root);
    const src = down(from.slice(0, -1));
    const dst = down(parent);
    const at = from[from.length - 1];
    let idx = !target || pos === "into" ? dst.length : target[target.length - 1] + (pos === "after" ? 1 : 0);
    if (src === dst && at < idx) idx--;
    if (src === dst && at === idx) return false;
    dst.splice(idx, 0, ...src.splice(at, 1));
    return true;
  };
  // A shadow tree of old paths is moved the same way and tells where every open tab ends up.
  const shadow = (items: Item[], base: Path): any[] => items.map((it, i) => ({ k: key([...base, i]), c: it.kind === "folder" ? shadow(it.items, [...base, i]) : [] }));
  const sh = shadow(ws.collection.items, []);
  if (!apply(sh, (n) => n.c)) return null;
  const where = new Map<string, Path>();
  const index = (l: any[], base: Path) => l.forEach((n, i) => (where.set(n.k, [...base, i]), index(n.c, [...base, i])));
  index(sh, []);
  editTree((root) => apply(root, (n) => n.items));
  const sel = selected();
  setTabs(tabs().map((t) => where.get(key(t)) ?? t));
  if (sel) setSelected(where.get(key(sel)) ?? sel);
  return where;
}

/** Ctrl+click multi-selection in the sidebar (tree paths). */
export const [multi, setMulti] = createSignal<Path[]>([]);

/** Moves all of `paths` (in tree order) next to / into the target, keeping their order. */
export function moveItems(paths: Path[], target: Path | null, pos: DropPos) {
  // drop items whose ancestor is also selected (they move along with it)
  let todo = paths.filter((p) => !paths.some((o) => o !== p && o.length < p.length && isPrefix(o, p)));
  todo = [...todo].sort((a, b) => { for (let i = 0; i < Math.min(a.length, b.length); i++) if (a[i] !== b[i]) return a[i] - b[i]; return a.length - b.length; });
  let tgt = target, at = pos;
  while (todo.length) {
    const [from, ...rest] = todo;
    const where = moveItem(from, tgt, at);
    const remap = (p: Path) => where?.get(key(p)) ?? p;
    todo = rest.map(remap);
    if (tgt) tgt = remap(tgt);
    if (where && pos !== "into") { tgt = where.get(key(from))!; at = "after"; } // next one goes behind the one just placed
  }
  setMulti([]);
}

export function renameItem(p: Path, name: string) {
  if (!p.length) return setWs("collection", "name", name);
  setWs("collection", "items", produce((root) => {
    const it = itemAt(p, root);
    if (it) it.name = name;
  }));
}

export { newRequest };

// ---- persistence -------------------------------------------------------------

export async function init() {
  try {
    const st = await invoke<string>("vault_status");
    setVault(st);
    if (st === "locked") return setVaultPrompt(st); // master password mode
    if (st === "none") { // first start: random key in the OS keychain, no prompt
      try { await invoke("vault_use_keychain"); setVault("unlocked"); }
      catch (e) { // nothing loads, so nothing is saved; the dialog lets the user set a master password instead
        setLoadError(`Schlüsselbund nicht verfügbar, Zugangsdaten würden unverschlüsselt gespeichert: ${e}`);
        return setVaultPrompt("none");
      }
    }
    const w = await invoke<Workspace>("load_workspace");
    if (!w.environments.some((e) => e.name === GLOBALS)) w.environments.push({ name: GLOBALS, variables: [] });
    setWs({ collection: w.collection, environments: w.environments });
    setWorkspacePath(w.path);
    if (!ws.environments.some((e) => e.name === envName())) setEnvName(ws.environments.find((e) => e.name !== GLOBALS)?.name ?? "");
    if (restoreTabs()) { // drop paths of items that no longer exist
      const { tabs: ts, selected: sel } = savedTabs();
      const open = ts.filter((p) => Array.isArray(p) && (p.length > 0 && !!itemAt(p)));
      setTabs(open);
      setSelected(sel && open.some((p) => key(p) === key(sel)) ? sel : open[0] ?? null);
    }
    setLoaded(true);
    if (!closeHooked) {
      closeHooked = true;
      void getCurrentWindow().onCloseRequested(async (e) => {
        e.preventDefault(); // wait for the pending debounced saves, then really close
        if (await flushSaves()) await getCurrentWindow().destroy(); // else stay open: the error is shown
      });
    }
  } catch (e) {
    setLoadError(String(e));
  }
}

let closeHooked = false;
/** Pending debounced saves; flushed when the window closes so the last edit is not lost. */
const flushers: (() => Promise<boolean | boolean[] | void> | undefined)[] = [];
/** Resolves false if any pending save failed. */
export const flushSaves = async () => (await Promise.all(flushers.map((f) => f()))).flat().every((ok) => ok !== false);

function autosave<T>(read: () => T, cmd: string, arg: string) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let pending: string | undefined;
  let first = true;
  const run = () => {
    clearTimeout(timer);
    const v = pending;
    pending = undefined;
    // a failed save stays pending (unless newer edits arrived), so the next flush retries it
    return v === undefined ? undefined : invoke(cmd, { [arg]: JSON.parse(v) }).then(() => true, (e) => (pending ??= v, setLoadError(String(e)), false));
  };
  flushers.push(run);
  createEffect(() => {
    if (!loaded()) return;
    const v = JSON.stringify(read());
    if (first) { first = false; return; } // skip the load itself
    pending = v;
    clearTimeout(timer);
    timer = setTimeout(run, 800);
  });
}
/** Flattens the tree to cheap digests: folders carry their scope, requests only their name.
 *  Request contents are not read here (that was a JSON copy of every request per keystroke);
 *  `markDirty` reports them instead. */
function snapshot(items: Item[], prefix: number[] = [], out = new Map<string, string>()) {
  items.forEach((it, i) => {
    const p = [...prefix, i];
    if (it.kind === "folder") {
      out.set(key(p), "F" + JSON.stringify({ ...it, items: it.items.length }));
      snapshot(it.items, p, out);
    } else out.set(key(p), "R" + it.name);
  });
  return out;
}

const hinted = new Set<string>(); // request paths edited since the last save
let forceFull = false;
const [dirtyTick, setDirtyTick] = createSignal(0);
/** Tells the autosave that the request at `p` changed, or (no path) that the tree changed in a way a name digest cannot see. */
function markDirty(p?: Path) {
  if (p) hinted.add(key(p));
  else forceFull = true;
  setDirtyTick(dirtyTick() + 1);
}

/** Collection saves: edits that only touch request contents go to disk one request at a time. */
function autosaveCollection() {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let prev: Map<string, string> | undefined;
  let prevMeta = "";
  let dirty = new Set<string>();
  let full = false;
  createEffect(() => {
    if (!loaded()) return;
    dirtyTick();
    const c = ws.collection;
    const meta = JSON.stringify({ name: c.name, scope: c.scope });
    const snap = snapshot(c.items);
    const old = prev;
    const oldMeta = prevMeta;
    prev = snap;
    prevMeta = meta;
    if (!old) return; // the load itself
    const sameShape = old.size === snap.size && [...snap.keys()].every((k) => old.has(k));
    for (const [k, v] of snap) {
      if (old.get(k) === v) continue;
      if (sameShape && v[0] === "R" && old.get(k)?.[0] === "R") dirty.add(k);
      else full = true;
    }
    hinted.forEach((k) => dirty.add(k));
    hinted.clear();
    if (forceFull) full = true;
    forceFull = false;
    if (!sameShape || meta !== oldMeta) full = true;
    clearTimeout(timer);
    timer = setTimeout(run, 800);
  });
  function run() {
    clearTimeout(timer);
    if (!dirty.size && !full) return undefined;
    const keys = [...dirty];
    const all = full;
    dirty = new Set();
    full = false;
    const retry = () => { keys.forEach((k) => dirty.add(k)); full ||= all; };
    const res = all
      ? invoke("save_collection", { collection: unwrap(ws.collection) })
      : Promise.all(keys.map((k) => {
          const path = k.split(".").map(Number);
          return invoke("save_request", { path, request: unwrap(itemAt(path)) });
        }));
    return res.then(() => true, (e) => (retry(), setLoadError(String(e)), false));
  }
  flushers.push(run);
}
createRoot(() => {
  // Every tab switch re-applies the bound environment, so a manual deselect/switch lasts only until the next tab.
  // Entering a collection without a binding deactivates only when coming from a bound one.
  let lastOwner: string | undefined;
  createEffect(on(() => [loaded(), selected()], () => { // only tab switches trigger it, not env edits
    if (!loaded()) return;
    const b = boundEnv(selected());
    const prev = lastOwner;
    lastOwner = b?.owner;
    if (b) setEnvName(b.env);
    else if (prev) setEnvName("");
  }));
  createEffect(() => { if (loaded()) saveTabs({ tabs: tabs(), selected: selected() }); });
  autosaveCollection();
  autosave(() => ws.environments, "save_environments", "environments");
});

// ---- sending -----------------------------------------------------------------

export const send = () => sendAt(selected());

/** OAuth authorization-code login ("Token holen"); returns a message for the UI. */
export async function authorize(auth: Auth): Promise<string> {
  const p = selected();
  try {
    await invoke("oauth_authorize", {
      auth: clone(auth),
      environment: clone(activeEnv()?.variables ?? []),
      globals: clone(ws.environments.find((e) => e.name === GLOBALS)?.variables ?? []),
      scopes: clone(p ? scopesFor(p) : []),
    });
    return "ok";
  } catch (e) {
    return String(e);
  }
}

/** Sends the request at `p` (current tab by default) and stores the reply; returns it. */
/** `data` = one runner iteration: its values act as variables for this call only. */
export async function sendAt(p: Path | null, data: Record<string, string> = {}, allowOutside = false): Promise<Reply | undefined> {
  const req = p && itemAt(p);
  if (!p || req?.kind !== "request") return;
  const k = key(p);
  if (sending[k]) return;
  const id = `${k}-${Date.now()}`;
  setSending(k, id);
  const base = (activeEnv()?.variables ?? []) as KeyValue[];
  const env = [...base.filter((x) => !(x.key in data)), ...Object.entries(data).map(([key, value]) => ({ key, value, enabled: true }))];
  try {
    const r = await invoke<SendResult>("send_request", {
      id,
      request: JSON.parse(JSON.stringify(unwrap(req), (kk, v) => (kk === "kind" && v === "request" ? undefined : v))),
      environment: JSON.parse(JSON.stringify(unwrap(env))),
      globals: clone(ws.environments.find((e) => e.name === GLOBALS)?.variables ?? []),
      scopes: clone(scopesFor(p)),
      allowOutside: allowOutside || outsideOk().includes(envName()),
    });
    // iteration values must not leak into the environment: put the real rows back
    for (const k of Object.keys(data)) { const o = base.find((x) => x.key === k && x.enabled); if (o) r.environment[k] = o.value; else delete r.environment[k]; }
    applyVars(ws.environments.find((e) => e.name === envName()), r.environment, "environments");
    applyVars(ws.environments.find((e) => e.name === GLOBALS), r.globals, "environments");
    applyVars(ws.collection.scope, r.collection_variables, "collection");
    logEntry({ name: req.name, method: r.sent.method, url: r.sent.url, res: r });
    return (setReplies(k, { ok: r }), { ok: r });
  } catch (e) {
    const m = /^OUTSIDE:(?:\\\\\?\\)?(.*)$/s.exec(String(e)); // a file variable points outside the workspace folder (drop Windows' \\?\ prefix)
    if (m) return new Promise((resolve) => setConfirmReq({
      msg: t(`Eine Datei-Variable liest „${m[1]}“ außerhalb des Workspace-Ordners und sendet den Inhalt an den Server. Trotzdem senden?`, `A file variable reads "${m[1]}" outside the workspace folder and sends its content to the server. Send anyway?`),
      label: t("Senden", "Send"),
      check: envName() ? t(`Nicht mehr fragen (Umgebung „${envName()}“)`, `Don't ask again (environment "${envName()}")`) : t("Nicht mehr fragen (ohne Umgebung)", "Don't ask again (no environment)"),
      ok: (remember) => {
        if (remember) setOutsideOk([...outsideOk(), envName()]);
        resolve(sendAt(p, data, true));
      },
      no: () => resolve({ error: t("Abgebrochen", "Cancelled") }),
    }));
    logEntry({ name: req.name, method: req.method, url: req.url, error: String(e) });
    return (setReplies(k, { error: String(e) }), { error: String(e) });
  } finally {
    setSending(k, undefined as unknown as string);
  }
}

export const cancel = () => {
  const p = selected();
  const id = p && sending[key(p)];
  if (id) invoke("cancel_request", { id });
};

/** Scripts write pm.environment / pm.globals / pm.collectionVariables back into their rows. */
function applyVars(target: { variables: KeyValue[] } | undefined, env: Record<string, string>, root: "environments" | "collection") {
  if (!target) return;
  const touch = (t: { variables: KeyValue[] }) => {
    // from_environment only returns enabled rows, so an enabled row that is gone was unset by a script
    t.variables = t.variables.filter((x) => !x.enabled || !x.key || x.key in env);
    for (const [k, v] of Object.entries(env)) {
      const row = t.variables.find((x) => x.key === k);
      if (row?.kind === "file") continue; // its value is the path; the env map only holds the content
      if (!row) t.variables.push({ key: k, value: v, enabled: true });
      else if (row.value !== v) row.value = v;
    }
  };
  if (root === "collection") setWs("collection", "scope", produce(touch as any));
  else setWs("environments", produce((list) => touch(list.find((x) => x.name === (target as Environment).name)!)));
}

// ---- import / export ---------------------------------------------------------
// Bundle = one JSON file with collection (+ optionally environments) for sharing via Git.

const BUNDLE = "pulserequest";
const clone = <T,>(v: T): T => JSON.parse(JSON.stringify(unwrap(v)));

/** Adds an imported collection as a new top-level folder (never overwrites) plus its environments. */
function merge(c: Collection, envs: Environment[]) {
  const fill = (items: Item[]) => items.forEach((i) => i.kind === "folder" && ((i.scope ??= emptyScope()), fill(i.items)));
  fill(c.items);
  const scope = c.scope ?? emptyScope();
  setWs("environments", produce((list) => {
    for (const e of envs) {
      let name = e.name, n = 2;
      while (list.some((x) => x.name === name)) name = `${e.name} (${n++})`;
      list.push({ ...e, name });
      scope.environment ??= name; // the first shipped environment becomes the collection's default
    }
  }));
  setWs("collection", "items", produce((r) => { r.push({ kind: "folder", name: c.name, items: c.items, scope }); }));
}

export function pickFile(accept: string): Promise<string | null> {
  return new Promise((resolve) => {
    const i = document.createElement("input");
    i.type = "file";
    i.accept = accept;
    i.onchange = () => resolve(i.files?.[0]?.text() as Promise<string> ?? null);
    i.oncancel = () => resolve(null);
    i.click();
  });
}

/** Native save dialog (Rust side); a blob <a download> does nothing in the Tauri WebView. */
export async function download(name: string, text: string) {
  try { await invoke("save_file", { name, text }); }
  catch (e) { setLoadError(`${t("Export fehlgeschlagen", "Export failed")}: ${e}`); }
}

/** Imports a PulseRequest bundle, a Postman v2.1 collection (.json) or an OpenAPI 3.x spec (.json/.yaml). */
export async function importFile() {
  const text = await pickFile(".json,.yaml,.yml");
  if (text) await importText(text);
}

export async function importText(text: string) {
  try {
    let bundle: any;
    try { bundle = JSON.parse(text); } catch { /* YAML */ }
    if (bundle?.[BUNDLE] && bundle.crypt) {
      askPassword(t("Passwort des verschlüsselten Exports", "Password of the encrypted export"), false, async (password) => {
        const r = await invoke<{ collection: Collection; environments: Environment[] }>("bundle_import", { bundle, password });
        merge(r.collection, r.environments);
      });
    } else if (bundle?.[BUNDLE]) merge(bundle.collection, bundle.environments ?? []);
    else {
      const r = await invoke<{ collection: Collection; environment: Environment | null }>("import_spec", { text });
      merge(r.collection, r.environment ? [r.environment] : []);
    }
    setLoadError("");
  } catch (e) {
    setLoadError(`${t("Import fehlgeschlagen", "Import failed")}: ${e}`);
  }
}

/** Secrets never leave the machine in exported bundles. */
const stripSecrets = (e: Environment): Environment => ({
  ...e, variables: e.variables.map((v) => (v.kind === "secret" ? { ...v, value: "" } : v)),
});

const fileName = (s: string) => s.replace(/[\\/:*?"<>|]+/g, "_").trim() || "export";

/** The whole collection (path = null/[]) or a single request/folder, wrapped as a collection. */
function scoped(path: Path | null): Collection {
  const it = path?.length ? itemAt(path) : undefined;
  return clone(it ? { name: it.name, items: [it], scope: emptyScope() } : ws.collection);
}

export function deleteEnv(name: string) {
  setWs("environments", produce((l) => { l.splice(l.findIndex((e) => e.name === name), 1); }));
  if (envName() === name) setEnvName("");
}

export function exportEnv(name: string) {
  const e = ws.environments.find((x) => x.name === name);
  if (e) return download(`${fileName(name)}.environment.json`, JSON.stringify(stripSecrets(clone(e)), null, 2) + "\n");
}

/** Without a password credentials are removed from the file; with one they stay, encrypted. */
export async function exportBundle(withEnvs: boolean, path: Path | null = null, password?: string) {
  const c = scoped(path);
  try {
    const b = await invoke("bundle_export", { collection: c, environments: withEnvs ? clone(ws.environments) : [], password: password ?? null });
    await download(`${fileName(c.name || "collection")}.pulse.json`, JSON.stringify(b, null, 2) + "\n");
  } catch (e) {
    setLoadError(`${t("Export fehlgeschlagen", "Export failed")}: ${e}`);
  }
}

export const exportEncrypted = (withEnvs: boolean, path: Path | null = null) =>
  askPassword(t("Passwort für den verschlüsselten Export", "Password for the encrypted export"), true, async (pw) => { await exportBundle(withEnvs, path, pw); });

export async function exportOpenApi(yaml: boolean, path: Path | null = null) {
  const base = activeEnv()?.variables.find((v) => v.key === "baseUrl" && v.enabled)?.value;
  const c = scoped(path);
  try {
    const text = await invoke<string>("export_openapi", { collection: c, baseUrl: base ?? null, yaml });
    await download(`${fileName(c.name || "openapi")}.openapi.${yaml ? "yaml" : "json"}`, text);
  } catch (e) {
    setLoadError(`${t("Export fehlgeschlagen", "Export failed")}: ${e}`);
  }
}
