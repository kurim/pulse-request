import { t } from "./i18n";
import { createSignal, For, Show } from "solid-js";
import { consoleLog, setConsoleLog } from "./store";
import type { ConsoleEntry } from "./store";
import { METHOD_COLOR } from "./types";

const statusColor = (s: number) => (s < 300 ? "text-ok" : s < 400 ? "text-sky-400" : s < 500 ? "text-amber-400" : "text-red-400");

function Fold(p: { title: string; children: any }) {
  const [open, setOpen] = createSignal(false);
  return (
    <div>
      <div class="cursor-pointer text-zinc-300 select-none" onClick={() => setOpen(!open())}>{open() ? "▾" : "▸"} {p.title}</div>
      <Show when={open()}><div class="pl-4 pb-1">{p.children}</div></Show>
    </div>
  );
}

const Rows = (p: { rows: [string, string][] }) =>
  <For each={p.rows} fallback={<span class="text-zinc-500">{t("(leer)", "(empty)")}</span>}>{([k, v]) => <div class="break-all"><span class="text-zinc-400">{k}: </span>{v}</div>}</For>;

const pretty = (b: string) => { try { return JSON.stringify(JSON.parse(b), null, 2); } catch { return b; } };
const Text = (p: { t: string }) => <pre class="whitespace-pre-wrap break-all text-zinc-200 max-h-64 overflow-auto">{p.t ? pretty(p.t) : <span class="text-zinc-500">{t("(leer)", "(empty)")}</span>}</pre>;

function Entry(p: { e: ConsoleEntry }) {
  const [open, setOpen] = createSignal(false);
  const r = () => p.e.res;
  return (
    <div class="border-b border-zinc-800 px-3 py-1">
      <div class="flex gap-2 items-baseline cursor-pointer select-none" onClick={() => setOpen(!open())}>
        <span class="text-zinc-500 w-3">{open() ? "▾" : "▸"}</span>
        <span class="text-zinc-500">{p.e.time}</span>
        <span class={`font-semibold ${METHOD_COLOR[p.e.method as keyof typeof METHOD_COLOR] ?? ""}`}>{p.e.method}</span>
        <span class="break-all flex-1">{p.e.url}</span>
        <Show when={r()}>{(x) => <span class={statusColor(x().status)}>{x().status} {x().status_text} <span class="text-zinc-500">{x().time_ms} ms</span></span>}</Show>
        <Show when={p.e.error}><span class="text-red-400">{t("Fehler", "Error")}</span></Show>
      </div>
      <Show when={p.e.error}><pre class="pl-5 text-red-400 whitespace-pre-wrap">{p.e.error}</pre></Show>
      <Show when={r()}>
        <For each={r()!.logs}>{(l) =>
          <div class="pl-5" classList={{ "text-red-400": l.level === "error", "text-amber-400": l.level === "warn" }}>{l.message}</div>}</For>
        <For each={r()!.tests}>{(t) =>
          <div class="pl-5" classList={{ "text-ok": t.passed, "text-red-400": !t.passed }}>{t.passed ? "✓" : "✗"} {t.name}{t.error && ` – ${t.error}`}</div>}</For>
      </Show>
      <Show when={open() && r()}>
        <div class="pl-5 mt-1">
          <Fold title="Network">
            <div><span class="text-zinc-400">Request: </span>{r()!.sent.method} {r()!.sent.url}</div>
            <div><span class="text-zinc-400">Status: </span>{r()!.status} {r()!.status_text}</div>
            <div><span class="text-zinc-400">{t("Zeit", "Time")}: </span>{r()!.time_ms} ms</div>
            <div><span class="text-zinc-400">{t("Größe", "Size")}: </span>{r()!.size} B</div>
          </Fold>
          <Fold title="Request Headers"><Rows rows={r()!.sent.headers} /></Fold>
          <Fold title="Request Body"><Text t={r()!.sent.body} /></Fold>
          <Fold title="Response Headers"><Rows rows={r()!.headers} /></Fold>
          <Fold title="Response Body"><Text t={r()!.body} /></Fold>
        </div>
      </Show>
    </div>
  );
}

export default function Console() {
  return (
    <div class="text-xs font-mono">
      <div class="px-3 py-1 flex"><button class="ml-auto text-zinc-400 hover:text-white" onClick={() => setConsoleLog([])}>{t("Leeren", "Clear")}</button></div>
      <For each={[...consoleLog()].reverse()} fallback={<div class="px-3 text-zinc-500">{t("Noch keine Requests. Gesendete Requests und console.log-Ausgaben erscheinen hier (neueste oben).", "No requests yet. Sent requests and console.log output appear here (newest first).")}</div>}>{(e) => <Entry e={e} />}</For>
    </div>
  );
}
