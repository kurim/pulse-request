import { createSignal, onMount, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import Select from "./Select";
import { lang, setLang, t, type Lang } from "./i18n";
import { restoreTabs, setRestoreTabs, setVaultPrompt, setLoadError, vaultMode, setVaultMode } from "./store";

export const [settingsOpen, setSettingsOpen] = createSignal(false);

export default function Settings() {
  const refresh = () => invoke<string>("vault_mode").then(setVaultMode);
  onMount(refresh);
  const useKey = () => invoke("vault_use_keychain").then(refresh).catch((e) => setLoadError(String(e)));
  const row = "flex items-center justify-between gap-6 py-3 border-b border-line last:border-b-0";
  return (
    <div class="fixed inset-0 bg-[#0a070f]/60 flex items-start justify-center pt-[12vh] px-4 z-10" onClick={() => setSettingsOpen(false)}>
      <div class="bg-side border border-edge rounded-2xl w-[720px] max-w-full flex flex-col p-5 shadow-[0_28px_80px_rgba(5,3,10,0.6)]" onClick={(e) => e.stopPropagation()}>
        <h2 class="text-base font-semibold mb-2">{t("Einstellungen", "Settings")}</h2>
        <div class={row}>
          <span>{t("Sprache", "Language")}</span>
          <Select class="w-40" value={lang()} options={[["de", "Deutsch"], ["en", "English"]]} onChange={(v) => setLang(v as Lang)} />
        </div>
        <label class={row + " cursor-pointer"}>
          <span>{t("Geöffnete Tabs beim Start wiederherstellen", "Restore open tabs on startup")}</span>
          <input type="checkbox" class="!p-0 !w-[15px] !h-[15px] accent-emerald-500" checked={restoreTabs()} onChange={(e) => setRestoreTabs(e.currentTarget.checked)} />
        </label>
        <div class={row}>
          <span class="whitespace-nowrap">{t("Schutz der Zugangsdaten (Tokens, Secrets)", "Protection of credentials (tokens, secrets)")}</span>
          <span class="flex items-center gap-3 whitespace-nowrap">
            <span class="text-xs opacity-70">{vaultMode() === "password" ? t("Master-Passwort", "Master password") : vaultMode() === "keychain" ? t("Windows-Schlüssel", "Windows key") : t("aus", "off")}</span>
            <Show when={vaultMode() === "password"} fallback={
              <button class="px-3 h-[30px] bg-field border border-edge rounded-lg hover:bg-[#262033]" onClick={() => { setSettingsOpen(false); setVaultPrompt("none"); }}>{t("Master-Passwort festlegen", "Set master password")}</button>
            }>
              <button class="px-3 h-[30px] bg-field border border-edge rounded-lg hover:bg-[#262033]" onClick={useKey}>{t("Windows-Schlüssel nutzen", "Use Windows key")}</button>
            </Show>
          </span>
        </div>
        <button class="self-end mt-4 px-[18px] h-[34px] bg-emerald-600 hover:bg-[#8a74a0] text-white font-semibold rounded-[9px]" onClick={() => setSettingsOpen(false)}>{t("Fertig", "Done")}</button>
      </div>
    </div>
  );
}
