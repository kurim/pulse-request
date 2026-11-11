import { createSignal, For, Show } from "solid-js";
import { produce } from "solid-js/store";
import KvTable from "./KvTable";
import { renameEnvBinding, setEditingEnvs, setEnvName, envName, ws, setWs } from "./store";

export default function EnvEditor() {
  const [idx, setIdx] = createSignal(Math.max(0, ws.environments.findIndex((e) => e.name === envName())));
  const env = () => ws.environments[idx()];
  return (
    <div class="fixed inset-0 bg-black/60 flex items-center justify-center z-10" onClick={() => setEditingEnvs(false)}>
      <div class="bg-zinc-900 border border-zinc-700 rounded-lg w-[760px] h-[520px] flex flex-col" onClick={(e) => e.stopPropagation()}>
        <div class="flex items-center gap-2 p-3 border-b border-zinc-800">
          <select value={idx()} onChange={(e) => setIdx(+e.currentTarget.value)}>
            <For each={ws.environments}>{(e, i) => <option value={i()}>{e.name}</option>}</For>
          </select>
          <button class="px-2 py-1 bg-zinc-800 rounded" onClick={() => {
            setWs("environments", produce((l) => { l.push({ name: `Env ${l.length + 1}`, variables: [] }); }));
            setIdx(ws.environments.length - 1);
          }}>+ Neu</button>
          <Show when={env()}>
            <input class="flex-1" value={env().name} onChange={(e) => {
              const old = env().name; const n = e.currentTarget.value.trim() || old;
              setWs("environments", idx(), "name", n); renameEnvBinding(old, n); if (envName() === old) setEnvName(n);
            }} />
            <button class="px-2 py-1 bg-zinc-800 hover:bg-red-800 rounded" onClick={() => {
              const gone = env().name;
              if (!window.confirm(`Environment „${gone}“ wirklich löschen?`)) return;
              setWs("environments", produce((l) => { l.splice(idx(), 1); }));
              setIdx(0); if (envName() === gone) setEnvName(ws.environments[0]?.name ?? "");
            }}>Löschen</button>
          </Show>
          <button class="ml-auto px-3 py-1 bg-emerald-600 rounded" onClick={() => setEditingEnvs(false)}>Fertig</button>
        </div>
        <div class="flex-1 overflow-auto">
          <Show when={env()} fallback={<p class="p-4 text-zinc-500">Noch keine Umgebung. Lege mit „+ Neu“ eine an.</p>}>
            <KvTable description kinds rows={env().variables} onChange={(rows) => setWs("environments", idx(), "variables", rows)} />
          </Show>
        </div>
      </div>
    </div>
  );
}
