import { t } from "./i18n";
import { For } from "solid-js";
import { closeTab, itemAt, key, nodeAt, openTab, selected, tabs } from "./store";
import { METHOD_COLOR } from "./types";
import TitleBar from "./TitleBar";
import { Ico, P } from "./icons";

/** Title row (environment / proxy / window controls, also the window drag area) with the request tabs below it. */
export default function TabBar() {
  return (
    <div data-tauri-drag-region class="flex flex-col bg-zinc-950 shrink-0 select-none">
      <div data-tauri-drag-region class="flex justify-end pr-2 pt-2 pb-1"><TitleBar /></div>
      <div class="flex items-end gap-0.5 pl-3 pr-2 overflow-x-auto overflow-y-hidden min-w-0">
        <For each={tabs()}>{(p) => {
          const req = () => itemAt(p);
          const name = () => req()?.name ?? nodeAt(p)?.name;
          const active = () => !!selected() && key(selected()!) === key(p);
          return (
            <div class="group flex items-center gap-2 h-9 pl-3 pr-2 max-w-56 shrink-0 cursor-pointer rounded-t-lg"
              classList={{ "bg-zinc-900 text-white font-medium": active(), "text-[#b4abc0] hover:bg-[#262033]": !active() }}
              onClick={() => openTab(p)}
              onMouseDown={(e) => e.button === 1 && e.preventDefault()} /* no autoscroll, it swallowed the click when the scrollbar was visible */
              onMouseUp={(e) => { if (e.button === 1) { e.preventDefault(); closeTab(p); } }}>
              {(req() as any)?.method
                ? <span class={`text-[10px] font-bold tracking-wide ${METHOD_COLOR[(req() as any).method as keyof typeof METHOD_COLOR]}`}>{(req() as any).method}</span>
                : <Ico d={P.folder} size={13} class="text-mute" />}
              <span class="truncate">{name()}</span>
              <button class="w-5 h-5 grid place-items-center rounded text-mute hover:bg-[#ff7a7a22] hover:text-[#ff9a9a]" title={t("Schließen (Strg+W)", "Close (Ctrl+W)")} onClick={(e) => { e.stopPropagation(); closeTab(p); }}>
                <Ico d={P.x} size={12} sw={2} />
              </button>
            </div>
          );
        }}</For>
      </div>
    </div>
  );
}
