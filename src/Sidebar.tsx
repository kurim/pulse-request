import { createSignal, For, Show } from "solid-js";
import { GLOBALS, addItem, askConfirm, duplicateItem, deleteEnv, exportEnv, setEditEnvName, dragging, dropTarget, editTree, envName, exportBundle, exportOpenApi, importFile, itemAt, key, moveItem, newRequest, openTab, removeItem, renameItem, selected, setDragging, setDropTarget, setEditingEnvs, setEnvName, ws, type DropPos, type Path } from "./store";
import { clamp, persisted, Splitter } from "./Resize";
import logo from "./assets/logo.png";
import { Ico, IconBtn, P } from "./icons";
import { t } from "./i18n";
import { setSettingsOpen } from "./Settings";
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
  const row = "group flex items-center gap-2 pr-1.5 h-7 cursor-pointer hover:bg-[#262033] rounded-md text-[#d6d0de]";
  const mark = () => {
    const t = dropTarget();
    return t && eq(t.path, p.path) ? t.pos : null;
  };
  const dropCls = () => ({ "border-t-2 border-t-blue-500": mark() === "before", "border-b-2 border-b-blue-500": mark() === "after", "bg-blue-900/40": mark() === "into", "opacity-40": !!dragging() && eq(dragging(), p.path) });
  const pad = { "padding-left": `${p.depth * 16 + 10}px` };
  const name = () => (
    <Show when={renaming()} fallback={<span class="truncate flex-1" onDblClick={() => setRenaming(true)}>{p.item.name}</span>}>
      <input class="flex-1 min-w-0 !py-0" value={p.item.name} ref={(e) => queueMicrotask(() => e.select())}
        onBlur={(e) => { renameItem(p.path, e.currentTarget.value || p.item.name); setRenaming(false); }}
        onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} onClick={(e) => e.stopPropagation()} />
    </Show>
  );
  const btn = "opacity-0 group-hover:opacity-100 text-mute hover:text-white px-1";
  return (
    <Show when={p.item.kind === "folder" ? (p.item as Extract<Item, { kind: "folder" }>) : undefined} fallback={
      <div class={row} classList={{ "bg-zinc-800! text-white font-medium": eq(selected(), p.path), ...dropCls() }} style={pad} {...dnd(p.path, false)} onClick={() => openTab(p.path)} onContextMenu={onCtx(p.path)}>
        <span class={`w-9 shrink-0 text-[10px] font-bold tracking-wide ${METHOD_COLOR[(p.item as any).method as keyof typeof METHOD_COLOR]}`}>{(p.item as any).method}</span>
        {name()}
        <button class={btn} title={t("Löschen", "Delete")} onClick={(e) => { e.stopPropagation(); removeItem(p.path); }}><Ico d={P.x} size={13} sw={2} /></button>
      </div>}>
      {(f) => (<>
        <div class={row} classList={{ "bg-zinc-800! text-white font-medium": eq(selected(), p.path), ...dropCls() }} style={pad} {...dnd(p.path, true)} onContextMenu={onCtx(p.path)} onClick={() => { setOpen(true); openTab(p.path); }}>
          <span class="text-mute hover:text-white" onClick={(e) => { e.stopPropagation(); setOpen(!open()); }}><Ico d={open() ? P.down : P.right} size={14} sw={2} /></span>{name()}
          <button class={btn} title={t("Request hinzufügen", "Add request")} onClick={(e) => { e.stopPropagation(); setOpen(true); addItem(p.path, newRequest()); }}><Ico d={P.plus} size={13} sw={2} /></button>
          <button class={btn} title={t("Löschen", "Delete")} onClick={(e) => { e.stopPropagation(); removeItem(p.path); }}><Ico d={P.x} size={13} sw={2} /></button>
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
  const item = "block w-full text-left px-2.5 py-1.5 rounded-lg hover:bg-[#352b42] normal-case tracking-normal text-zinc-200";
  const run = (f: () => unknown) => () => { setOpen(false); f(); };
  return (
    <span>
      <IconBtn d={P.swap} title="Import / Export" onClick={() => setOpen(!open())} />
      <Show when={open()}>
        <div class="absolute left-2 right-2 top-[104px] z-10 bg-pop border border-edge rounded-xl shadow-2xl p-1.5 text-xs">
          <button class={item} onClick={run(importFile)}>{t("Importieren (OpenAPI, Postman, .pulse.json)", "Import (OpenAPI, Postman, .pulse.json)")}</button>
          <button class={item} onClick={run(() => exportBundle(false))}>{t("Export: nur Collection (.pulse.json)", "Export: collection only (.pulse.json)")}</button>
          <button class={item} onClick={run(() => exportBundle(true))}>{t("Export: Collection + Environments (.pulse.json)", "Export: collection + environments (.pulse.json)")}</button>
          <button class={item} onClick={run(() => exportOpenApi(true))}>Export: OpenAPI YAML</button>
          <button class={item} onClick={run(() => exportOpenApi(false))}>Export: OpenAPI JSON</button>
        </div>
      </Show>
    </span>
  );
}

export default function Sidebar() {
  const head = "flex items-center justify-between px-4 pt-3 pb-1.5 text-[11px] font-semibold uppercase tracking-[0.08em] text-mute";
  return (
    <aside class="relative shrink-0 border-r border-line flex flex-col bg-side" style={{ width: `${sideW()}px` }}>
      <Splitter dir="x" class="absolute right-0 top-0 bottom-0" onDrag={(d) => setSideW(clamp(sideW() + d, 180, 600))} />
      <div data-tauri-drag-region class="flex items-center gap-2.5 px-4 pt-[18px] pb-3 select-none">
        <img src={logo} alt="" class="w-[34px] h-9 object-contain pointer-events-none" />
        <span class="font-semibold text-[15px] tracking-tight text-[#e8e5eb] pointer-events-none">PulseRequest</span>
      </div>
      <div class={head}>
        <span>Collections</span>
        <span class="flex gap-0.5 normal-case tracking-normal">
          <ShareMenu />
          <IconBtn d={P.plus} title={t("Neuer Request", "New request")} onClick={() => addItem(null, newRequest())} />
          <IconBtn d={P.folderPlus} title={t("Neuer Ordner", "New folder")} onClick={() => addItem(null, { kind: "folder", name: t("Neuer Ordner", "New folder"), items: [], scope: emptyScope() })} />
        </span>
      </div>
      <div class="flex-1 overflow-auto px-2 py-1" onDragOver={(e) => dragging() && e.preventDefault()}
        onDrop={(e) => { e.preventDefault(); const f = dragging(); if (f) moveItem(f, null, "into"); setDragging(null); setDropTarget(null); }}>
        <For each={ws.collection.items}>{(it, i) => <Node item={it} path={[i()]} depth={0} />}</For>
      </div>
      <Show when={ctx()}>{(c) => {
        const mi = "block w-full text-left px-2.5 py-1.5 rounded-lg hover:bg-[#352b42]";
        const path = c().path; // read once: c() is stale after setCtx(null)
        const go = (f: () => unknown) => () => { setCtx(null); f(); };
        return (<>
          <div class="fixed inset-0 z-20" onClick={() => setCtx(null)} onContextMenu={(e) => { e.preventDefault(); setCtx(null); }} />
          <div class="fixed z-30 bg-pop border border-edge rounded-xl shadow-2xl p-1.5 text-xs min-w-48" style={{ left: `${c().x}px`, top: `${c().y}px` }}>
            <button class={mi} onClick={go(() => exportBundle(false, path))}>Export: .pulse.json</button>
            <button class={mi} onClick={go(() => exportOpenApi(true, path))}>Export: OpenAPI YAML</button>
            <button class={mi} onClick={go(() => exportOpenApi(false, path))}>Export: OpenAPI JSON</button>
            <Show when={path.length}><button class={`${mi} flex justify-between`} onClick={go(() => duplicateItem(path))}>{t("Duplizieren", "Duplicate")}<span class="text-mute">Ctrl+D</span></button></Show>
            <button class={`${mi} text-red-400`} onClick={go(() => removeItem(path))}>{t("Löschen", "Delete")}</button>
          </div>
        </>);
      }}</Show>
      <Show when={envCtx()}>{(c) => {
        const mi = "block w-full text-left px-2.5 py-1.5 rounded-lg hover:bg-[#352b42]";
        const name = c().name; // read once: c() is stale after setEnvCtx(null)
        const go = (f: () => unknown) => () => { setEnvCtx(null); f(); };
        return (<>
          <div class="fixed inset-0 z-20" onClick={() => setEnvCtx(null)} onContextMenu={(e) => { e.preventDefault(); setEnvCtx(null); }} />
          <div class="fixed z-30 bg-pop border border-edge rounded-xl shadow-2xl p-1.5 text-xs min-w-48" style={{ left: `${c().x}px`, top: `${c().y}px` }}>
            <button class={mi} onClick={go(() => setEnvName(envName() === name ? "" : name))}>{envName() === name ? t("Deaktivieren", "Deactivate") : t("Aktivieren", "Activate")}</button>
            <button class={mi} onClick={go(() => { setEditEnvName(name); setEditingEnvs(true); })}>{t("Bearbeiten", "Edit")}</button>
            <button class={mi} onClick={go(() => exportEnv(name))}>Export: .json</button>
            <Show when={name !== GLOBALS}>
              <button class={`${mi} text-red-400`} onClick={go(() => askConfirm(t(`Environment „${name}“ wirklich löschen?`, `Really delete environment "${name}"?`), () => deleteEnv(name)))}>{t("Löschen", "Delete")}</button>
            </Show>
          </div>
        </>);
      }}</Show>
      <div class="border-t border-line max-h-[40%] flex flex-col">
        <div class={head}>
          <span class="cursor-pointer hover:text-white" onClick={() => setEnvOpen(!envOpen())}><Ico d={envOpen() ? P.down : P.right} size={13} sw={2} class="inline -mt-0.5" /> Environments</span>
          <IconBtn d={P.gear} title={t("Environments bearbeiten", "Edit environments")} size={16} onClick={() => { setEditEnvName(""); setEditingEnvs(true); }} />
        </div>
        <Show when={envOpen()}>
          <div class="overflow-auto px-2 pb-2">
            <For each={ws.environments}>{(e) => (
              <div class="flex items-center gap-2 px-2.5 h-7 rounded-md cursor-pointer text-[#d6d0de] hover:bg-[#262033]" classList={{ "bg-zinc-800! text-white": envName() === e.name }}
                onContextMenu={(ev) => { ev.preventDefault(); setEnvCtx({ x: ev.clientX, y: ev.clientY, name: e.name }); }}
                title={envName() === e.name ? t("Aktiv, Klick zum Deaktivieren", "Active, click to deactivate") : t("Aktivieren", "Activate")} onClick={() => setEnvName(envName() === e.name ? "" : e.name)}>
                <span class="truncate flex-1">{e.name === GLOBALS ? "Globals" : e.name}</span>
                <Show when={envName() === e.name}><span class="w-[7px] h-[7px] rounded-full bg-ok" /></Show>
              </div>)}</For>
          </div>
        </Show>
      </div>
      <button class="flex items-center gap-2.5 px-4 h-10 shrink-0 border-t border-line text-mute hover:text-[#e8e5eb] hover:bg-[#262033]" onClick={() => setSettingsOpen(true)}>
        <Ico d={P.gear} size={16} />{t("Einstellungen", "Settings")}
      </button>
    </aside>
  );
}
void itemAt; void editTree;
