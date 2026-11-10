import { For, onMount, Show } from "solid-js";
import EnvEditor from "./EnvEditor";
import RequestPanel from "./RequestPanel";
import ResponsePanel from "./ResponsePanel";
import Sidebar from "./Sidebar";
import TitleBar, { applyProxy } from "./TitleBar";
import TabBar from "./TabBar";
import ScopePanel from "./ScopePanel";
import { closeTab, currentNode, currentRequest, editingEnvs, init, loaded, loadError, selected, send, workspacePath } from "./store";

export default function App() {
  onMount(() => {
    init();
    applyProxy();
    addEventListener("keydown", (e) => {
      if (!e.ctrlKey) return;
      if (e.key === "Enter") (e.preventDefault(), send());
      else if (e.key === "w" && selected()) (e.preventDefault(), closeTab(selected()!));
    });
  });
  return (<div class="flex flex-col h-full">
    <TitleBar />
    <Show when={loaded()} fallback={<div class="p-6 text-zinc-400 flex-1">{loadError() || "Lade Workspace …"}</div>}>
      <div class="flex flex-1 min-h-0">
        <Sidebar />
        <main class="flex-1 min-w-0 flex flex-col">
          <TabBar />
          <Show when={currentRequest()} fallback={
            <Show when={currentNode()} fallback={
              <div class="m-auto text-zinc-500 text-center">Wähle links einen Request oder lege einen neuen an.<br />
                <span class="text-xs">Workspace: {workspacePath()}</span></div>}>
              <For each={[selected()!.join(".")]}>{() => <ScopePanel path={selected()!} />}</For>
            </Show>}>
            {/* re-keyed per request so editors start fresh */}
            <For each={[selected()!.join(".")]}>{() => (<>
              <div class="flex-1 min-h-0 basis-1/2"><RequestPanel /></div>
              <div class="flex-1 min-h-0 basis-1/2"><ResponsePanel /></div>
            </>)}</For>
          </Show>
          <Show when={loadError()}><div class="bg-red-900/60 text-red-200 px-3 py-1 text-xs">{loadError()}</div></Show>
        </main>
        <Show when={editingEnvs()}><EnvEditor /></Show>
      </div>
    </Show>
  </div>);
}
