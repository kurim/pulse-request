import { createSignal, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { t } from "./i18n";
import { init, loaded, setVault, setVaultPrompt, vaultPrompt } from "./store";

/** Unlock dialog (password set) or first-start dialog (no password yet). */
export default function VaultPrompt() {
  const [pw, setPw] = createSignal("");
  const [pw2, setPw2] = createSignal("");
  const [err, setErr] = createSignal("");
  const setting = () => vaultPrompt() === "none";
  async function submit(e: Event) {
    e.preventDefault();
    if (setting() && pw() !== pw2()) return setErr(t("Die Passwörter stimmen nicht überein.", "The passwords do not match."));
    try {
      await invoke(setting() ? "vault_enable" : "vault_unlock", { password: pw() });
    } catch (x) {
      return setErr(String(x) === "wrong password" ? t("Falsches Passwort.", "Wrong password.") : String(x));
    }
    setVault("unlocked");
    setVaultPrompt("");
    setPw(""); setPw2(""); setErr("");
    if (!loaded()) init();
  }
  function skip() {
    try { localStorage.setItem("pulse.noVault", "1"); } catch { /* private mode */ }
    setVaultPrompt("");
    if (!loaded()) init();
  }
  return (
    <Show when={vaultPrompt()}>
      <div class="fixed inset-0 bg-[#0a070f] flex items-center justify-center z-50">
        <form class="bg-side border border-edge rounded-2xl p-5 w-[420px] max-w-full space-y-3 shadow-[0_28px_80px_rgba(5,3,10,0.6)]" onSubmit={submit}>
          <h2 class="text-base font-semibold">{setting() ? t("Passwort festlegen", "Set a password") : t("PulseRequest entsperren", "Unlock PulseRequest")}</h2>
          <Show when={setting()}>
            <p class="text-xs opacity-80">{t(
              "Tokens, Passwörter, API-Keys und Secret-Variablen werden damit verschlüsselt gespeichert. Ohne das Passwort sind sie nicht wiederherstellbar.",
              "Tokens, passwords, API keys and secret variables are stored encrypted with it. Without the password they cannot be recovered.")}</p>
          </Show>
          <input type="password" autofocus placeholder={t("Passwort", "Password")} value={pw()} onInput={(e) => setPw(e.currentTarget.value)} />
          <Show when={setting()}>
            <input type="password" placeholder={t("Passwort wiederholen", "Repeat password")} value={pw2()} onInput={(e) => setPw2(e.currentTarget.value)} />
          </Show>
          <Show when={err()}><div class="text-red-400 text-xs">{err()}</div></Show>
          <div class="flex justify-end gap-2">
            <Show when={setting()}>
              <button type="button" class="px-3.5 py-1.5 bg-field border border-edge rounded-lg hover:bg-[#262033]" onClick={skip}>{t("Später", "Later")}</button>
            </Show>
            <button type="submit" disabled={!pw()} class="px-3.5 py-1.5 bg-emerald-600 hover:bg-[#8a74a0] text-white font-semibold rounded-lg disabled:opacity-50">{setting() ? t("Festlegen", "Set") : t("Entsperren", "Unlock")}</button>
          </div>
        </form>
      </div>
    </Show>
  );
}
