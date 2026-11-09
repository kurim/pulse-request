import { createEffect, createRoot, createSignal } from "solid-js";
import { createStore, produce, reconcile, unwrap } from "solid-js/store";
import { invoke } from "@tauri-apps/api/core";
import type { Collection, Environment, Item, KeyValue, Request, SendResult, Workspace } from "./types";
import { newRequest } from "./types";

export type Path = number[];
export type Reply = { ok: SendResult } | { error: string };

export const [ws, setWs] = createStore<{ collection: Collection; environments: Environment[] }>({
  collection: { name: "", items: [] },
  environments: [],
});

export const [workspacePath, setWorkspacePath] = createSignal("");
export const [loaded, setLoaded] = createSignal(false);
export const [loadError, setLoadError] = createSignal("");
export const [selected, setSelected] = createSignal<Path | null>(null);
export const [envName, setEnvNameRaw] = createSignal(localStorage.getItem("pulse.env") ?? "");
export const [editingEnvs, setEditingEnvs] = createSignal(false);
export const [replies, setReplies] = createStore<Record<string, Reply>>({});
export const [sending, setSending] = createStore<Record<string, string>>({}); // key -> request id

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

export const activeEnv = () => ws.environments.find((e) => e.name === envName());
export const knownVars = () =>
  new Set((activeEnv()?.variables ?? []).filter((v) => v.enabled).map((v) => v.key));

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
}

/** Structural edit (add/rename/delete); clears cached responses since paths shift. */
export function editTree(fn: (items: Item[]) => void) {
  setWs("collection", "items", produce(fn));
  setReplies(reconcile({}));
}

export function addItem(folder: Path | null, item: Item) {
  editTree((root) => {
    const list = folder ? (itemAt(folder, root) as Extract<Item, { kind: "folder" }>).items : root;
    list.push(item);
  });
  if (item.kind === "request") setSelected([...(folder ?? []), (folder ? (itemAt(folder) as any).items : ws.collection.items).length - 1]);
}

export function removeItem(p: Path) {
  editTree((root) => {
    const parent = p.length > 1 ? (itemAt(p.slice(0, -1), root) as Extract<Item, { kind: "folder" }>).items : root;
    parent.splice(p[p.length - 1], 1);
  });
  setSelected(null);
}

export function renameItem(p: Path, name: string) {
  setWs("collection", "items", produce((root) => {
    const it = itemAt(p, root);
    if (it) it.name = name;
  }));
}

export { newRequest };

// ---- persistence -------------------------------------------------------------

export async function init() {
  try {
    const w = await invoke<Workspace>("load_workspace");
    setWs({ collection: w.collection, environments: w.environments });
    setWorkspacePath(w.path);
    if (!ws.environments.some((e) => e.name === envName())) setEnvName(ws.environments[0]?.name ?? "");
    setLoaded(true);
  } catch (e) {
    setLoadError(String(e));
  }
}

function autosave<T>(read: () => T, cmd: string, arg: string) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let first = true;
  createEffect(() => {
    if (!loaded()) return;
    const v = JSON.stringify(read());
    if (first) { first = false; return; } // skip the load itself
    clearTimeout(timer);
    timer = setTimeout(() => invoke(cmd, { [arg]: JSON.parse(v) }).catch((e) => setLoadError(String(e))), 400);
  });
}
createRoot(() => {
  autosave(() => ws.collection, "save_collection", "collection");
  autosave(() => ws.environments, "save_environments", "environments");
});

// ---- sending -----------------------------------------------------------------

export async function send() {
  const p = selected();
  const req = currentRequest();
  if (!p || !req) return;
  const k = key(p);
  if (sending[k]) return;
  const id = `${k}-${Date.now()}`;
  setSending(k, id);
  const env = (activeEnv()?.variables ?? []) as KeyValue[];
  try {
    const r = await invoke<SendResult>("send_request", {
      id,
      request: JSON.parse(JSON.stringify(unwrap(req), (kk, v) => (kk === "kind" && v === "request" ? undefined : v))),
      environment: JSON.parse(JSON.stringify(unwrap(env))),
    });
    setReplies(k, { ok: r });
    applyEnvironment(r.environment);
  } catch (e) {
    setReplies(k, { error: String(e) });
  } finally {
    setSending(k, undefined as unknown as string);
  }
}

export const cancel = () => {
  const p = selected();
  const id = p && sending[key(p)];
  if (id) invoke("cancel_request", { id });
};

/** pm.environment.set() in scripts writes back into the active environment. */
function applyEnvironment(env: Record<string, string>) {
  const name = envName();
  setWs("environments", produce((list) => {
    const e = list.find((x) => x.name === name);
    if (!e) return;
    for (const [k, v] of Object.entries(env)) {
      const row = e.variables.find((x) => x.key === k);
      if (!row) e.variables.push({ key: k, value: v, enabled: true });
      else if (row.value !== v) row.value = v;
    }
  }));
}
