import { createSignal, For, Show } from "solid-js";
import { GLOBALS, addItem, askConfirm, deleteEnv, exportEnv, setEditEnvName, dragging, dropTarget, editTree, envName, exportBundle, exportOpenApi, importFile, itemAt, key, moveItem, newRequest, openTab, removeItem, renameItem, selected, setDragging, setDropTarget, setEditingEnvs, setEnvName, ws, type DropPos, type Path } from "./store";
import { clamp, persisted, Splitter } from "./Resize";
import { emptyScope, METHOD_COLOR, type Item } from "./types";

const [ctx, setCtx] = createSignal<{ x: number; y: number; path: Path } | null>(null);
const [envCtx, setEnvCtx] = createSignal<{ x: number; y: number; name: string } | null>(null);
const onCtx = (path: Path) => (e: MouseEvent) => { e.preventDefault(); e.stopPropagation(); setCtx({ x: e.clientX, y: e.clientY, path }); };

const [opened, setOpened] = persisted<string[]>("pulse.openFolders", []); // shortcut: keyed by index path, moving items can shift state
const [sideW, setSideW] = persisted("pulse.sidebarW", 256);
const [envOpen, setEnvOpen] = persisted("pulse.envOpen", true);

const eq = (a: Path | null, b: Path) => !!a && key(a) === key(b);

/** HTML5 drag & drop for a tree row: top/bottom quarter = before/after, middle of a folder = into. */
function dnd(path: Path, folder: boolean) {
  const pos = (e: DragEvent): DropPos => {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const y = (e.clientY - r.top) / r.height;
    return folder ? (y < 0.25 ? "before" : y > 0.75 ? "after" : "into") : y < 0.5 ? "before" : "after";
  };
  return {
    draggable: true,
    onDragStart: (e: DragEvent) => { e.dataTransfer!.effectAllowed = "move"; e.dataTransfer!.setData("text/plain", key(path)); setDragging(path); },
    onDragEnd: () => { setDragging(null); setDropTarget(null); },
    onDragOver: (e: DragEvent) => { if (!dragging()) return; e.preventDefault(); e.stopPropagation(); setDropTarget({ path, pos: pos(e) }); },
    onDrop: (e: DragEvent) => {
      e.preventDefault(); e.stopPropagation();
      const from = dragging();
      if (from) moveItem(from, path, pos(e));
      setDragging(null); setDropTarget(null);
    },
  };
}

function Node(p: { item: Item; path: Path; depth: number }) {
  const k = key(p.path);
  const open = () => opened().includes(k);
  const setOpen = (v: boolean) => setOpened(v ? [...opened().filter((x) => x !== k), k] : opened().filter((x) => x !== k));
  const [renaming, setRenaming] = createSignal(false);
  const row = "group flex items-center gap-1 pr-1 py-0.5 cursor-pointer hover:bg-zinc-800 rounded";
  const mark = () => {
    const t = dropTarget();
    return t && eq(t.path, p.path) ? t.pos : null;
  };
  const dropCls = () => ({ "border-t-2 border-t-blue-500": mark() === "before", "border-b-2 border-b-blue-500": mark() === "after", "bg-blue-900/40": mark() === "into", "opacity-40": !!dragging() && eq(dragging(), p.path) });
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
      <div class={row} classList={{ "bg-zinc-800": eq(selected(), p.path), ...dropCls() }} style={pad} {...dnd(p.path, false)} onClick={() => openTab(p.path)} onContextMenu={onCtx(p.path)}>
        <span class={`w-10 text-[10px] font-bold ${METHOD_COLOR[(p.item as any).method as keyof typeof METHOD_COLOR]}`}>{(p.item as any).method}</span>
        {name()}
        <button class={btn} title="Löschen" onClick={(e) => { e.stopPropagation(); removeItem(p.path); }}>×</button>
      </div>}>
      {(f) => (<>
        <div class={row} classList={{ "bg-zinc-800": eq(selected(), p.path), ...dropCls() }} style={pad} {...dnd(p.path, true)} onContextMenu={onCtx(p.path)} onClick={() => { setOpen(true); openTab(p.path); }}>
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
  const item = "block w-full text-left px-3 py-1 hover:bg-zinc-700 normal-case tracking-normal text-zinc-200";
  const run = (f: () => unknown) => () => { setOpen(false); f(); };
  return (
    <span>
      <button title="Import / Export" class="hover:text-white" onClick={() => setOpen(!open())}>⇅</button>
      <Show when={open()}>
        <div class="absolute left-2 right-2 top-9 z-10 bg-zinc-800 border border-zinc-700 rounded shadow-lg py-1 text-xs">
          <button class={item} onClick={run(importFile)}>Importieren (OpenAPI, Postman, .pulse.json)</button>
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
    <aside class="relative shrink-0 border-r border-zinc-800 flex flex-col bg-zinc-900/60" style={{ width: `${sideW()}px` }}>
      <Splitter dir="x" class="absolute right-0 top-0 bottom-0" onDrag={(d) => setSideW(clamp(sideW() + d, 180, 600))} />
      <div class={head}>
        <span>Collections</span>
        <span class="flex gap-2 text-sm">
          <ShareMenu />
          <button title="Neuer Request" class="hover:text-white" onClick={() => addItem(null, newRequest())}>＋</button>
          <button title="Neuer Ordner" class="hover:text-white" onClick={() => addItem(null, { kind: "folder", name: "Neuer Ordner", items: [], scope: emptyScope() })}>📁</button>
        </span>
      </div>
      <div class="flex-1 overflow-auto px-1" onDragOver={(e) => dragging() && e.preventDefault()}
        onDrop={(e) => { e.preventDefault(); const f = dragging(); if (f) moveItem(f, null, "into"); setDragging(null); setDropTarget(null); }}>
        <For each={ws.collection.items}>{(it, i) => <Node item={it} path={[i()]} depth={0} />}</For>
      </div>
      <Show when={ctx()}>{(c) => {
        const mi = "block w-full text-left px-3 py-1 hover:bg-zinc-700";
        const path = c().path; // read once: c() is stale after setCtx(null)
        const go = (f: () => unknown) => () => { setCtx(null); f(); };
        return (<>
          <div class="fixed inset-0 z-20" onClick={() => setCtx(null)} onContextMenu={(e) => { e.preventDefault(); setCtx(null); }} />
          <div class="fixed z-30 bg-zinc-800 border border-zinc-700 rounded shadow-lg py-1 text-xs min-w-48" style={{ left: `${c().x}px`, top: `${c().y}px` }}>
            <button class={mi} onClick={go(() => exportBundle(false, path))}>Export: .pulse.json</button>
            <button class={mi} onClick={go(() => exportOpenApi(true, path))}>Export: OpenAPI YAML</button>
            <button class={mi} onClick={go(() => exportOpenApi(false, path))}>Export: OpenAPI JSON</button>
            <button class={`${mi} text-red-400`} onClick={go(() => removeItem(path))}>Löschen</button>
          </div>
        </>);
      }}</Show>
      <Show when={envCtx()}>{(c) => {
        const mi = "block w-full text-left px-3 py-1 hover:bg-zinc-700";
        const name = c().name; // read once: c() is stale after setEnvCtx(null)
        const go = (f: () => unknown) => () => { setEnvCtx(null); f(); };
        return (<>
          <div class="fixed inset-0 z-20" onClick={() => setEnvCtx(null)} onContextMenu={(e) => { e.preventDefault(); setEnvCtx(null); }} />
          <div class="fixed z-30 bg-zinc-800 border border-zinc-700 rounded shadow-lg py-1 text-xs min-w-48" style={{ left: `${c().x}px`, top: `${c().y}px` }}>
            <button class={mi} onClick={go(() => setEnvName(envName() === name ? "" : name))}>{envName() === name ? "Deaktivieren" : "Aktivieren"}</button>
            <button class={mi} onClick={go(() => { setEditEnvName(name); setEditingEnvs(true); })}>Bearbeiten</button>
            <button class={mi} onClick={go(() => exportEnv(name))}>Export: .json</button>
            <Show when={name !== GLOBALS}>
              <button class={`${mi} text-red-400`} onClick={go(() => askConfirm(`Environment „${name}“ wirklich löschen?`, () => deleteEnv(name)))}>Löschen</button>
            </Show>
          </div>
        </>);
      }}</Show>
      <div class="border-t border-zinc-800 max-h-[40%] flex flex-col">
        <div class={head}>
          <span class="cursor-pointer hover:text-white" onClick={() => setEnvOpen(!envOpen())}>{envOpen() ? "▾" : "▸"} Environments</span>
          <button class="hover:text-white text-sm" title="Environments bearbeiten" onClick={() => { setEditEnvName(""); setEditingEnvs(true); }}>⚙</button>
        </div>
        <Show when={envOpen()}>
          <div class="overflow-auto px-1 pb-2">
            <For each={ws.environments}>{(e) => (
              <div class="flex items-center gap-1 px-2 py-0.5 rounded cursor-pointer hover:bg-zinc-800" classList={{ "bg-zinc-800": envName() === e.name }}
                onContextMenu={(ev) => { ev.preventDefault(); setEnvCtx({ x: ev.clientX, y: ev.clientY, name: e.name }); }}
                title={envName() === e.name ? "Aktiv, Klick zum Deaktivieren" : "Aktivieren"} onClick={() => setEnvName(envName() === e.name ? "" : e.name)}>
                <span class="truncate flex-1">{e.name === GLOBALS ? "Globals" : e.name}</span>
                <Show when={envName() === e.name}><span class="text-emerald-400">✓</span></Show>
              </div>)}</For>
          </div>
        </Show>
      </div>
    </aside>
  );
}
void itemAt; void editTree;
