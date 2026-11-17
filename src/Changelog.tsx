import { createSignal, For, Show } from "solid-js";
import md from "../CHANGELOG.md?raw";
import { t } from "./i18n";
import { availableVersion, checkForUpdate, installUpdate, updateError, updateState } from "./Updater";

export const [changelogOpen, setChangelogOpen] = createSignal(false);

// Minimal renderer for the subset of Markdown used in CHANGELOG.md (headings, bullets, `code`, [links]).
const inline = (s: string) => s.replace(/`([^`]+)`/g, "$1").replace(/\[([^\]]+)\]\([^)]*\)/g, "$1");
const lines = md.split("\n").slice(md.split("\n").findIndex((l) => l.startsWith("## ")));

export default function Changelog() {
  return (
    <div class="fixed inset-0 bg-[#0a070f]/60 flex items-start justify-center pt-[8vh] px-4 z-10" onClick={() => setChangelogOpen(false)}>
      <div class="bg-side border border-edge rounded-2xl w-[620px] max-w-full max-h-[80vh] flex flex-col p-5 shadow-[0_28px_80px_rgba(5,3,10,0.6)]" onClick={(e) => e.stopPropagation()}>
        <h2 class="text-base font-semibold mb-1">{t("Änderungsprotokoll", "Changelog")}</h2>
        <div class="text-xs text-mute mb-3">{t("Installierte Version", "Installed version")} {__APP_VERSION__}</div>
        <div class="flex flex-col items-start gap-2 text-xs mb-3">
          <Show when={updateState() === "available"} fallback={
            <button class="px-3 h-8 whitespace-nowrap border border-edge rounded-lg hover:bg-[#262033] disabled:opacity-50" disabled={updateState() === "checking" || updateState() === "installing"} onClick={checkForUpdate}>
              {updateState() === "checking" ? t("Suche …", "Checking …") : updateState() === "installing" ? t("Installiere …", "Installing …") : t("Nach Updates suchen", "Check for updates")}
            </button>}>
            <button class="px-3 h-8 whitespace-nowrap bg-emerald-600 hover:bg-[#8a74a0] text-white font-semibold rounded-lg" onClick={installUpdate}>
              {t("Update installieren und neu starten", "Install update and restart")} ({availableVersion()})
            </button>
          </Show>
          <Show when={updateState() === "none"}><span class="text-mute">{t("Du bist auf dem neuesten Stand.", "You are up to date.")}</span></Show>
          <Show when={updateState() === "error"}><span class="text-red-400 break-words" title={updateError()}>{t("Update-Prüfung fehlgeschlagen", "Update check failed")}: {updateError()}</span></Show>
        </div>
        <div class="overflow-y-auto text-sm space-y-1 pr-1">
          <For each={lines}>{(l) =>
            l.startsWith("## ") ? <h3 class="text-sm font-semibold mt-4 first:mt-0">{inline(l.slice(3)).replace(/[[\]]/g, "")}</h3>
            : l.startsWith("### ") ? <div class="text-xs uppercase tracking-wide text-mute mt-2">{l.slice(4)}</div>
            : l.startsWith("- ") ? <div class="pl-3 -indent-3">• {inline(l.slice(2))}</div>
            : l.trim() ? <div class="text-mute">{inline(l)}</div> : null
          }</For>
        </div>
        <button class="self-end mt-4 px-[18px] h-[34px] bg-emerald-600 hover:bg-[#8a74a0] text-white font-semibold rounded-[9px]" onClick={() => setChangelogOpen(false)}>{t("Schließen", "Close")}</button>
      </div>
    </div>
  );
}
