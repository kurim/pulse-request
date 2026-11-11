import { createSignal, For, Show } from "solid-js";
import { clamp, persisted, Splitter } from "./Resize";
import { consoleLog, consoleOpen, setConsoleLog, setConsoleOpen } from "./store";
import type { ConsoleEntry } from "./store";
import { METHOD_COLOR } from "./types";

const [height, setHeight] = persisted("pulse.consoleH", 220);

const statusColor = (s: number) => (s < 300 ? "text-emerald-400" : s < 400 ? "text-sky-400" : s < 500 ? "text-amber-400" : "text-red-400");

function Section(p: { title: string; rows?: [string, string][]; text?: string }) {
  return (
    <Show when={p.rows?.length || p.text}>
      <div class="mt-1.5 text-zinc-400">{p.title}</div>
      <Show when={p.rows} fallback={<pre class="whitespace-pre-wrap break-all text-zinc-200 max-h-48 overflow-auto">{p.text}</pre>}>
        <For each={p.rows}>{([k, v]) => <div class="break-all"><span class="text-zinc-400">{k}: </span>{v}</div>}</For>
      </Show>
    </Show>
  );
}

function Entry(p: { e: ConsoleEntry }) {
  const [open, setOpen] = createSignal(false);
  const [net, setNet] = createSignal(false);
  const r = () => p.e.res;
  return (
    <div class="border-b border-zinc-800 px-3 py-1">
      <div class="flex gap-2 items-baseline cursor-pointer select-none" onClick={() => setOpen(!open())}>
        <span class="text-zinc-500 w-3">{open() ? "▾" : "▸"}</span>
        <span class="text-zinc-500">{p.e.time}</span>
        <span class={`font-semibold ${METHOD_COLOR[p.e.method as keyof typeof METHOD_COLOR] ?? ""}`}>{p.e.method}</span>
        <span class="break-all flex-1">{p.e.url}</span>
        <Show when={r()}>{(x) => <span class={statusColor(x().status)}>{x().status} {x().status_text} <span class="text-zinc-500">{x().time_ms} ms</span></span>}</Show>
        <Show when={p.e.error}><span class="text-red-400">Fehler</span></Show>
      </div>
      <Show when={p.e.error}><pre class="pl-5 text-red-400 whitespace-pre-wrap">{p.e.error}</pre></Show>
      <Show when={r()}>
        <For each={r()!.logs}>{(l) =>
          <div class="pl-5" classList={{ "text-red-400": l.level === "error", "text-amber-400": l.level === "warn" }}>{l.message}</div>}</For>
        <For each={r()!.tests}>{(t) =>
          <div class="pl-5" classList={{ "text-emerald-400": t.passed, "text-red-400": !t.passed }}>{t.passed ? "✓" : "✗"} {t.name}{t.error && ` – ${t.error}`}</div>}</For>
      </Show>
      <Show when={open() && r()}>
        <div class="pl-5 mt-1">
          <div class="cursor-pointer text-zinc-300 select-none" onClick={() => setNet(!net())}>{net() ? "▾" : "▸"} Network</div>
          <Show when={net()}>
            <div class="pl-4">
              <Section title="Request Headers" rows={r()!.sent.headers} />
              <Section title="Request Body" text={r()!.sent.body} />
              <Section title="Response Headers" rows={r()!.headers} />
              <Section title="Response Body" text={r()!.body} />
            </div>
          </Show>
        </div>
      </Show>
    </div>
  );
}

export default function Console() {
  return (
    <div class="shrink-0 border-t border-zinc-700 flex flex-col text-xs font-mono" style={consoleOpen() ? { height: `${height()}px` } : {}}>
      <Show when={consoleOpen()}>
        <Splitter dir="y" onDrag={(d) => setHeight(clamp(height() - d, 80, 900))} class="border-b border-zinc-800" />
      </Show>
      <div class="flex gap-3 px-3 py-1 items-center bg-zinc-900/60">
        <button class="font-semibold" onClick={() => setConsoleOpen(!consoleOpen())}>
          {consoleOpen() ? "▾" : "▸"} Console{consoleLog().length > 0 && ` (${consoleLog().length})`}
        </button>
        <Show when={consoleOpen()}>
          <button class="ml-auto text-zinc-400 hover:text-white" onClick={() => setConsoleLog([])}>Leeren</button>
        </Show>
      </div>
      <Show when={consoleOpen()}>
        <div class="flex-1 min-h-0 overflow-auto flex flex-col-reverse">
          <div>
            <For each={consoleLog()} fallback={<div class="p-3 text-zinc-500">Noch keine Requests. Gesendete Requests und console.log-Ausgaben erscheinen hier.</div>}>{(e) => <Entry e={e} />}</For>
          </div>
        </div>
      </Show>
    </div>
  );
}
