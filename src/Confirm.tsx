import { t } from "./i18n";
import { createSignal, Show } from "solid-js";
import { confirmReq, setConfirmReq } from "./store";

export default function Confirm() {
  const [checked, setChecked] = createSignal(false);
  const close = () => { setChecked(false); setConfirmReq(null); };
  return (
    <Show when={confirmReq()}>{(c) => (
      <div class="fixed inset-0 bg-[#0a070f]/60 flex items-center justify-center z-50" onClick={() => { c().no?.(); close(); }}>
        <div class="bg-side border border-edge rounded-2xl p-5 w-96 space-y-4 shadow-[0_28px_80px_rgba(5,3,10,0.6)]" onClick={(e) => e.stopPropagation()}>
          <p>{c().msg}</p>
          <Show when={c().check}>
            <label class="flex items-center gap-2 text-sm cursor-pointer">
              <input type="checkbox" class="!p-0 !w-[15px] !h-[15px] accent-emerald-500" checked={checked()} onChange={(e) => setChecked(e.currentTarget.checked)} />
              {c().check}
            </label>
          </Show>
          <div class="flex justify-end gap-2">
            <button class="px-3.5 py-1.5 bg-field border border-edge rounded-lg hover:bg-[#262033]" onClick={() => { c().no?.(); close(); }}>{t("Abbrechen", "Cancel")}</button>
            <button class="px-3.5 py-1.5 bg-[#c94a4a] hover:bg-[#d65a5a] rounded-lg text-white" onClick={() => { c().ok(checked()); close(); }}>{c().label ?? t("Löschen", "Delete")}</button>
          </div>
        </div>
      </div>)}
    </Show>
  );
}
