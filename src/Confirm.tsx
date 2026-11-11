import { Show } from "solid-js";
import { confirmReq, setConfirmReq } from "./store";

export default function Confirm() {
  return (
    <Show when={confirmReq()}>{(c) => (
      <div class="fixed inset-0 bg-black/60 flex items-center justify-center z-50" onClick={() => setConfirmReq(null)}>
        <div class="bg-zinc-900 border border-zinc-700 rounded-lg p-4 w-96 space-y-4" onClick={(e) => e.stopPropagation()}>
          <p>{c().msg}</p>
          <div class="flex justify-end gap-2">
            <button class="px-3 py-1 bg-zinc-800 rounded" onClick={() => setConfirmReq(null)}>Abbrechen</button>
            <button class="px-3 py-1 bg-red-700 hover:bg-red-600 rounded text-white" onClick={() => { c().ok(); setConfirmReq(null); }}>Löschen</button>
          </div>
        </div>
      </div>)}
    </Show>
  );
}
