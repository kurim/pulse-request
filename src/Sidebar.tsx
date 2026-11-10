import { createSignal, For, Show } from "solid-js";
import { addItem, editTree, envName, exportBundle, exportOpenApi, importFile, itemAt, key, newRequest, openTab, removeItem, renameItem, selected, setEditingEnvs, setEnvName, ws, type Path } from "./store";
import { emptyScope, METHOD_COLOR, type Item } from "./types";

const eq = (a: Path | null, b: Path) => !!a && key(a) === key(b);

function Node(p: { item: Item; path: Path; depth: number }) {
  const [open, setOpen] = createSignal(true);
  const [renaming, setRenaming] = createSignal(false);
  const row = "group flex items-center gap-1 pr-1 py-0.5 cursor-pointer hover:bg-zinc-800 rounded";
  const pad = { "padding-left": `${p.depth * 12 + 6}px` };
  const name = () => (
    <Show when={renaming()} fallback={<span class="truncate flex-1" onDblClick={() => setRenaming(true)}>{p.item.name}</span>}>
      <input class="flex-1 min-w-0 !py-0" value={p.item.name} ref={(e) => queueMicrotask(() => e.select())}
        onBlur={(e) => { renameItem(p.path, e.currentTarget.value || p.item.name); setRenaming(false); }}
        onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} onClick={(e) => e.stopPropagation()} />
    </Show>
  );
  const btn = "opacity-0 group-hover:opacity-100 text-zinc-500 hover:text-white px-0.5";
  return (
    <Show when={p.item.kind === "folder" ? (p.item as Extract<Item, { kind: "folder" }>) : undefined} fallback={
      <div class={row} classList={{ "bg-zinc-800": eq(selected(), p.path) }} style={pad} onClick={() => openTab(p.path)}>
        <span class={`w-10 text-[10px] font-bold ${METHOD_COLOR[(p.item as any).method as keyof typeof METHOD_COLOR]}`}>{(p.item as any).method}</span>
        {name()}
        <button class={btn} title="Löschen" onClick={(e) => { e.stopPropagation(); removeItem(p.path); }}>×</button>
      </div>}>
      {(f) => (<>
        <div class={row} classList={{ "bg-zinc-800": eq(selected(), p.path) }} style={pad} onClick={() => { setOpen(true); openTab(p.path); }}>
          <span class="w-4 text-zinc-500 hover:text-white" onClick={(e) => { e.stopPropagation(); setOpen(!open()); }}>{open() ? "▾" : "▸"}</span>{name()}
          <button class={btn} title="Request hinzufügen" onClick={(e) => { e.stopPropagation(); setOpen(true); addItem(p.path, newRequest()); }}>+</button>
          <button class={btn} title="Löschen" onClick={(e) => { e.stopPropagation(); removeItem(p.path); }}>×</button>
        </div>
        <Show when={open()}>
          <For each={f().items}>{(c, i) => <Node item={c} path={[...p.path, i()]} depth={p.depth + 1} />}</For>
        </Show>
      </>)}
    </Show>
  );
}

function ShareMenu() {
  const [open, setOpen] = createSignal(false);
  const item = "block w-full text-left px-3 py-1 hover:bg-zinc-700 whitespace-nowrap normal-case tracking-normal text-zinc-200";
  const run = (f: () => unknown) => () => { setOpen(false); f(); };
  return (
    <span class="relative">
      <button title="Import / Export" class="hover:text-white" onClick={() => setOpen(!open())}>⇅</button>
      <Show when={open()}>
        <div class="absolute right-0 top-6 z-10 bg-zinc-800 border border-zinc-700 rounded shadow-lg py-1 text-xs">
          <button class={item} onClick={run(importFile)}>Importieren … (OpenAPI / .pulse.json)</button>
          <button class={item} onClick={run(() => exportBundle(false))}>Export: Collection (.pulse.json)</button>
          <button class={item} onClick={run(() => exportBundle(true))}>Export: Collection + Environments</button>
          <button class={item} onClick={run(() => exportOpenApi(true))}>Export: OpenAPI YAML</button>
          <button class={item} onClick={run(() => exportOpenApi(false))}>Export: OpenAPI JSON</button>
        </div>
      </Show>
    </span>
  );
}

export default function Sidebar() {
  const head = "flex items-center justify-between px-3 py-2 text-xs uppercase tracking-wide text-zinc-500";
  return (
    <aside class="w-64 shrink-0 border-r border-zinc-800 flex flex-col bg-zinc-900/60">
      <div class={head}>
        <span>Collections</span>
        <span class="flex gap-2 text-sm">
          <ShareMenu />
          <button title="Neuer Request" class="hover:text-white" onClick={() => addItem(null, newRequest())}>＋</button>
          <button title="Neuer Ordner" class="hover:text-white" onClick={() => addItem(null, { kind: "folder", name: "Neuer Ordner", items: [], scope: emptyScope() })}>📁</button>
        </span>
      </div>
      <div class="mx-1 px-2 py-0.5 mb-1 font-semibold truncate cursor-pointer hover:bg-zinc-800 rounded" classList={{ "bg-zinc-800": eq(selected(), []) }}
        title="Collection-Übersicht" onClick={() => openTab([])}>{ws.collection.name}</div>
      <div class="flex-1 overflow-auto px-1">
        <For each={ws.collection.items}>{(it, i) => <Node item={it} path={[i()]} depth={0} />}</For>
      </div>
      <div class="border-t border-zinc-800">
        <div class={head}>
          <span>Environments</span>
          <button class="hover:text-white text-sm" title="Environments bearbeiten" onClick={() => setEditingEnvs(true)}>⚙</button>
        </div>
        <div class="px-3 pb-3">
          <select class="w-full" value={envName()} onChange={(e) => setEnvName(e.currentTarget.value)}>
            <option value="">Keine Umgebung</option>
            <For each={ws.environments}>{(e) => <option value={e.name}>{e.name}</option>}</For>
          </select>
        </div>
      </div>
    </aside>
  );
}
void itemAt; void editTree;
