import { t } from "./i18n";
import { createSignal, For, Show } from "solid-js";
import { produce } from "solid-js/store";
import Select from "./Select";
import KvTable from "./KvTable";
import { askConfirm, deleteEnv, exportEnv, editEnvName, renameEnvBinding, setEditingEnvs, setEnvName, envName, ws, setWs } from "./store";

export default function EnvEditor() {
  const [idx, setIdx] = createSignal(Math.max(0, ws.environments.findIndex((e) => e.name === (editEnvName() || envName()))));
  const env = () => ws.environments[idx()];
  return (
    <div class="fixed inset-0 bg-[#0a070f]/60 flex items-start justify-center pt-[12vh] px-4 z-10" onClick={() => setEditingEnvs(false)}>
      <div class="bg-side border border-edge rounded-2xl w-[760px] max-w-full h-[520px] max-h-[80vh] flex flex-col shadow-[0_28px_80px_rgba(5,3,10,0.6)]" onClick={(e) => e.stopPropagation()}>
        <div class="flex items-center flex-wrap gap-2 p-5 pb-3">
          <Select class="!h-[38px] !rounded-[9px] min-w-36" value={String(idx())} options={ws.environments.map((e, i) => [String(i), e.name])} onChange={(v) => setIdx(+v)} />
          <button class="px-3 h-[38px] bg-field border border-edge rounded-[9px] hover:bg-[#262033]" onClick={() => {
            setWs("environments", produce((l) => { l.push({ name: `Env ${l.length + 1}`, variables: [] }); }));
            setIdx(ws.environments.length - 1);
          }}>{t("+ Neu", "+ New")}</button>
          <Show when={env()}>
            <input class="flex-1 min-w-32 !h-[38px] !rounded-[9px]" value={env().name} onChange={(e) => {
              const old = env().name; const n = e.currentTarget.value.trim() || old;
              setWs("environments", idx(), "name", n); renameEnvBinding(old, n); if (envName() === old) setEnvName(n);
            }} />
            <button class="px-3.5 h-[38px] bg-field border border-edge rounded-[9px] hover:bg-[#262033]" onClick={() => exportEnv(env().name)}>{t("Export", "Export")}</button>
            <button class="px-3.5 h-[38px] bg-field border border-edge rounded-[9px] text-[#ff9a9a] hover:bg-[#262033]" onClick={() => {
              const gone = env().name;
              askConfirm(t(`Environment „${gone}“ wirklich löschen?`, `Really delete environment "${gone}"?`), () => { deleteEnv(gone); setIdx(0); });
            }}>{t("Löschen", "Delete")}</button>
          </Show>
          <button class="ml-auto px-[18px] h-[38px] bg-emerald-600 hover:bg-[#8a74a0] text-white font-semibold rounded-[9px]" onClick={() => setEditingEnvs(false)}>{t("Fertig", "Done")}</button>
        </div>
        <div class="flex-1 overflow-auto">
          <Show when={env()} fallback={<p class="p-5 text-mute">{t("Noch keine Umgebung. Lege mit „+ Neu“ eine an.", "No environment yet. Create one with “+ New”.")}</p>}>
            <KvTable description kinds rows={env().variables} onChange={(rows) => setWs("environments", idx(), "variables", rows)} />
          </Show>
        </div>
      </div>
    </div>
  );
}
