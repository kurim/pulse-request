import { For, Show } from "solid-js";
import { closeTab, itemAt, key, nodeAt, openTab, selected, tabs } from "./store";
import { METHOD_COLOR } from "./types";

export default function TabBar() {
  return (
    <Show when={tabs().length}>
      <div class="flex overflow-x-auto border-b border-zinc-800 bg-zinc-900/60 shrink-0">
        <For each={tabs()}>{(p) => {
          const req = () => itemAt(p);
          const name = () => req()?.name ?? nodeAt(p)?.name;
          const active = () => !!selected() && key(selected()!) === key(p);
          return (
            <div class="group flex items-center gap-1.5 pl-3 pr-1.5 py-1.5 max-w-52 shrink-0 cursor-pointer border-r border-zinc-800 border-t-2"
              classList={{ "bg-zinc-800 border-t-emerald-500": active(), "border-t-transparent text-zinc-400 hover:bg-zinc-800/60": !active() }}
              onClick={() => openTab(p)} onAuxClick={(e) => e.button === 1 && closeTab(p)}>
              <span class={`text-[10px] font-bold ${METHOD_COLOR[(req() as any)?.method as keyof typeof METHOD_COLOR] ?? ""}`}>{(req() as any)?.method ?? "📁"}</span>
              <span class="truncate text-xs">{name()}</span>
              <button class="text-zinc-500 hover:text-white px-1" title="Schließen (Strg+W)" onClick={(e) => { e.stopPropagation(); closeTab(p); }}>×</button>
            </div>
          );
        }}</For>
      </div>
    </Show>
  );
}
