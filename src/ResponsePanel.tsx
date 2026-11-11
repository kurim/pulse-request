import { invoke } from "@tauri-apps/api/core";
import { createMemo, createSignal, For, Match, Show, Switch } from "solid-js";
import CodeEditor from "./CodeEditor";
import Console from "./Console";
import { Ico, P } from "./icons";
import { consoleLog, key, replies, selected, sending } from "./store";

const TABS = ["Body", "Headers", "Cookies", "Tests", "Console"] as const;
const fmtSize = (n: number) => (n < 1024 ? `${n} B` : n < 1048576 ? `${(n / 1024).toFixed(1)} KB` : `${(n / 1048576).toFixed(1)} MB`);

export default function ResponsePanel() {
  const [tab, setTab] = createSignal<(typeof TABS)[number]>("Body");
  const [view, setView] = createSignal<"Pretty" | "Raw" | "Preview">("Pretty");
  const reply = () => replies[key(selected()!)];
  const res = () => { const r = reply(); return r && "ok" in r ? r.ok : undefined; };
  const err = () => { const r = reply(); return r && "error" in r ? r.error : undefined; };
  const pretty = createMemo(() => {
    const b = res()?.body ?? "";
    try { return JSON.stringify(JSON.parse(b), null, 2); } catch { return b; }
  });
  const isJson = () => pretty() !== res()?.body || /^\s*[[{]/.test(res()?.body ?? "");
  const isHtml = () => /html/i.test(res()?.headers.find(([k]) => k.toLowerCase() === "content-type")?.[1] ?? "");
  const cookies = () => res()?.headers.filter(([k]) => k.toLowerCase() === "set-cookie").map(([, v]) => v) ?? [];
  const statusColor = () => { const s = res()!.status; return s < 300 ? "text-ok" : s < 400 ? "text-sky-400" : s < 500 ? "text-amber-400" : "text-red-400"; };

  return (
    <div class="flex flex-col h-full min-h-0 bg-pane">
      <Show when={res()} fallback={
        <div class="flex-1 grid place-items-center p-6 overflow-auto">
          <Show when={sending[key(selected()!)]} fallback={err() ? <pre class="text-red-400 whitespace-pre-wrap">{err()}</pre> : (
            <div class="flex flex-col items-center gap-2.5 text-center">
              <div class="w-11 h-11 rounded-xl bg-card text-emerald-500 grid place-items-center"><Ico d={P.pulse} size={20} /></div>
              <div class="text-sm font-medium text-[#e8e5eb]">Noch keine Antwort</div>
              <div class="flex items-center gap-1.5 text-mute">
                <kbd class="px-[7px] py-0.5 rounded-md bg-card border border-zinc-800 text-xs text-[#c9c1d4]">Strg</kbd>+
                <kbd class="px-[7px] py-0.5 rounded-md bg-card border border-zinc-800 text-xs text-[#c9c1d4]">Enter</kbd>
                <span>oder „Send“</span>
              </div>
            </div>)}>
            <span class="text-mute">Sende …</span>
          </Show>
        </div>}>
        <div class="flex gap-4 px-5 items-center border-b border-line">
          <span class={`font-semibold px-2 py-0.5 rounded-md bg-card ${statusColor()}`}>{res()!.status} {res()!.status_text}</span>
          <span class="text-zinc-400">{res()!.time_ms} ms</span>
          <span class="text-zinc-400">{fmtSize(res()!.size)}</span>
          <div class="flex gap-1 ml-4">
            <For each={TABS}>{(t) =>
              <button class="h-10 px-2.5 border-b-2 -mb-px" classList={{ "border-emerald-500 text-white font-medium": tab() === t, "border-transparent text-mute hover:text-[#e8e5eb]": tab() !== t }}
                onClick={() => setTab(t)}>{t}{t === "Console" && consoleLog().length > 0 && ` (${consoleLog().length})`}{t === "Tests" && res()!.tests.length > 0 && ` (${res()!.tests.filter((x) => x.passed).length}/${res()!.tests.length})`}{t === "Cookies" && cookies().length > 0 && ` (${cookies().length})`}</button>}
            </For>
          </div>
          <Show when={tab() === "Body"}>
            <div class="ml-auto flex gap-2 text-xs">
              <For each={["Pretty", "Raw", "Preview"] as const}>{(v) =>
                <button classList={{ "text-emerald-400": view() === v, "text-zinc-500": view() !== v }} onClick={() => setView(v)}>{v}</button>}</For>
            </div>
          </Show>
        </div>
        <div class="flex-1 min-h-0 overflow-auto">
          <Switch>
            <Match when={tab() === "Body"}>
              <Show when={view() === "Preview"} fallback={
                <CodeEditor readOnly lang={view() === "Pretty" && isJson() ? "json" : "text"} value={view() === "Pretty" ? pretty() : res()!.body} />}>
                {isHtml()
                  ? <iframe class="w-full h-full bg-white" sandbox="" srcdoc={res()!.body} />
                  : <p class="p-3 text-zinc-500">Vorschau gibt es nur für HTML-Antworten.</p>}
              </Show>
            </Match>
            <Match when={tab() === "Headers"}>
              <table class="text-xs w-full"><tbody>
                <For each={res()!.headers}>{([k, v]) => <tr class="border-b border-zinc-800"><td class="px-3 py-1 text-zinc-400 align-top whitespace-nowrap">{k}</td><td class="px-3 py-1 break-all">{v}</td></tr>}</For>
              </tbody></table>
            </Match>
            <Match when={tab() === "Cookies"}>
              <div class="px-3 pt-2 text-xs text-zinc-500">Cookies werden automatisch gespeichert und mitgeschickt (bis zum Beenden der App).
                <button class="ml-2 underline hover:text-white" onClick={() => invoke("clear_cookies")}>Cookie-Jar leeren</button></div>
              <ul class="p-3 text-xs space-y-1 font-mono">
                <For each={cookies()} fallback={<li class="text-zinc-500">Keine Set-Cookie-Header.</li>}>{(c) => <li class="break-all">{c}</li>}</For>
              </ul>
            </Match>
            <Match when={tab() === "Tests"}>
              <ul class="p-3 text-xs space-y-1 font-mono">
                <For each={res()!.tests} fallback={<li class="text-zinc-500">Keine Tests (pm.test im After-response-Script).</li>}>{(t) =>
                  <li classList={{ "text-ok": t.passed, "text-red-400": !t.passed }}>{t.passed ? "✓" : "✗"} {t.name}{t.error && <span class="text-zinc-400"> – {t.error}</span>}</li>}</For>
              </ul>
            </Match>
            <Match when={tab() === "Console"}><Console /></Match>
          </Switch>
        </div>
      </Show>
    </div>
  );
}
