import { createSignal, Show } from "solid-js";
import { t } from "./i18n";
import { passReq, setPassReq } from "./store";

/** Password for an encrypted export (asked twice) or import. */
export default function PasswordPrompt() {
  const [pw, setPw] = createSignal("");
  const [pw2, setPw2] = createSignal("");
  const [err, setErr] = createSignal("");
  const close = () => { setPassReq(null); setPw(""); setPw2(""); setErr(""); };
  return (
    <Show when={passReq()}>{(r) => (
      <div class="fixed inset-0 bg-[#0a070f]/60 flex items-center justify-center z-50" onClick={close}>
        <form class="bg-side border border-edge rounded-2xl p-5 w-96 space-y-3 shadow-[0_28px_80px_rgba(5,3,10,0.6)]" onClick={(e) => e.stopPropagation()} onSubmit={async (e) => {
          e.preventDefault();
          if (r().repeat && pw() !== pw2()) return setErr(t("Die Passwörter stimmen nicht überein.", "The passwords do not match."));
          try { await r().ok(pw()); close(); }
          catch (x) { setErr(String(x) === "wrong password" ? t("Falsches Passwort.", "Wrong password.") : String(x)); }
        }}>
          <p>{r().msg}</p>
          <input type="password" autofocus placeholder={t("Passwort", "Password")} value={pw()} onInput={(e) => setPw(e.currentTarget.value)} />
          <Show when={r().repeat}>
            <input type="password" placeholder={t("Passwort wiederholen", "Repeat password")} value={pw2()} onInput={(e) => setPw2(e.currentTarget.value)} />
          </Show>
          <Show when={err()}><div class="text-red-400 text-xs">{err()}</div></Show>
          <div class="flex justify-end gap-2">
            <button type="button" class="px-3.5 py-1.5 bg-field border border-edge rounded-lg hover:bg-[#262033]" onClick={close}>{t("Abbrechen", "Cancel")}</button>
            <button type="submit" disabled={!pw()} class="px-3.5 py-1.5 bg-emerald-600 hover:bg-[#8a74a0] text-white font-semibold rounded-lg disabled:opacity-50">OK</button>
          </div>
        </form>
      </div>)}
    </Show>
  );
}
