import { createEffect, For, onMount, Show } from "solid-js";
import EnvEditor from "./EnvEditor";
import RequestPanel from "./RequestPanel";
import ResponsePanel from "./ResponsePanel";
import Sidebar from "./Sidebar";
import TitleBar, { applyProxy } from "./TitleBar";
import { clamp, persisted, Splitter } from "./Resize";
import Confirm from "./Confirm";
import PasswordPrompt from "./PasswordPrompt";
import Settings, { settingsOpen } from "./Settings";
import VaultPrompt from "./VaultPrompt";
import { checkForUpdate } from "./Updater";
import Changelog, { changelogOpen } from "./Changelog";
import { t } from "./i18n";
import TabBar from "./TabBar";
import ScopePanel from "./ScopePanel";
import { invoke } from "@tauri-apps/api/core";
import { closeTab, duplicateItem, importText, currentNode, currentRequest, editingEnvs, init, loaded, loadError, selected, send, workspacePath } from "./store";

const [reqH, setReqH] = persisted("pulse.requestH", 340);

export default function App() {
  onMount(() => {
    setTimeout(checkForUpdate, 5000); // silent: a dot on the info button shows an available update
    init();
    createEffect(() => loaded() && invoke("app_ready"));
    setTimeout(() => invoke("app_ready"), 10000); // never leave the splash stuck if loading fails
    applyProxy();
    // OS file drops only; in-app tree drags carry no "Files" (native drop is off in tauri.conf for those)
    const files = (e: DragEvent) => e.dataTransfer?.types.includes("Files");
    addEventListener("dragover", (e) => files(e) && e.preventDefault());
    addEventListener("drop", async (e) => {
      if (!files(e)) return;
      e.preventDefault();
      for (const f of e.dataTransfer!.files) if (/\.(json|ya?ml)$/i.test(f.name)) await importText(await f.text());
    });
    addEventListener("keydown", (e) => {
      if (!e.ctrlKey) return;
      if (e.key === "Enter") (e.preventDefault(), send());
      else if (e.key === "d" && selected()) (e.preventDefault(), duplicateItem(selected()!));
      else if (e.key === "w" && selected()) (e.preventDefault(), closeTab(selected()!));
    });
  });
  return (<div class="flex flex-col h-full">
    <Show when={loaded()} fallback={<><div data-tauri-drag-region class="flex justify-end h-10 pr-2 pt-2 bg-zinc-950"><TitleBar /></div><div class="p-6 text-red-400 flex-1">{loadError()}</div></>}>
      <div class="flex flex-1 min-h-0">
        <Sidebar />
        <main class="flex-1 min-w-0 flex flex-col">
          <TabBar />
          <Show when={currentRequest()} fallback={
            <Show when={currentNode()} fallback={
              <div data-tauri-drag-region class="m-auto text-mute text-center">{t("Wähle links einen Request oder lege einen neuen an.", "Pick a request on the left or create a new one.")}<br />
                <span class="text-xs">{t("Workspace", "Workspace")}: {workspacePath()}</span></div>}>
              <For each={[selected()!.join(".")]}>{() => <ScopePanel path={selected()!} />}</For>
            </Show>}>
            {/* re-keyed per request so editors start fresh */}
            <For each={[selected()!.join(".")]}>{() => (<>
              <div class="min-h-24 shrink-0" style={{ height: `${reqH()}px`, "max-height": "70%" }}><RequestPanel /></div>
              <Splitter dir="y" onDrag={(d) => setReqH(clamp(reqH() + d, 96, 2000))} class="border-t border-line" />
              <div class="flex-1 min-h-24"><ResponsePanel /></div>
            </>)}</For>
          </Show>
          <Show when={loadError()}><div class="bg-red-900/60 text-red-200 px-3 py-1 text-xs">{loadError()}</div></Show>
        </main>
        <Show when={editingEnvs()}><EnvEditor /></Show>
      </div>
    </Show>
    <Show when={settingsOpen()}><Settings /></Show>
    <VaultPrompt />
    <Show when={changelogOpen()}><Changelog /></Show>
    <Confirm />
    <PasswordPrompt />
  </div>);
}
