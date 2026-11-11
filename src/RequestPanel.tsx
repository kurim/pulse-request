import { migrate } from "./migrate";
import { invoke } from "@tauri-apps/api/core";
import { createResource, createSignal, For, Match, Show, Switch } from "solid-js";
import CodeEditor from "./CodeEditor";
import KvTable from "./KvTable";
import { Ico, P } from "./icons";
import { authorize, cancel, currentRequest, key, knownVars, selected, send, sending, updateRequest } from "./store";
import { METHOD_COLOR, METHODS, type Auth, type KeyValue, type Body, type Method, type RawKind } from "./types";

/** The URL field shows `base?enabled=params`; typing in it rewrites the enabled rows (disabled rows stay). */
const query = (rows: KeyValue[]) => rows.filter((r) => r.enabled && r.key).map((r) => (r.value ? `${r.key}=${r.value}` : r.key)).join("&");
const parseQuery = (q: string, old: KeyValue[]): KeyValue[] => {
  const prev = old.filter((r) => r.enabled);
  const rows = q.split("&").filter(Boolean).map((p, i) => {
    const [k, ...v] = p.split("=");
    return { ...(prev[i]?.key === k ? prev[i] : {}), key: k, value: v.join("="), enabled: true } as KeyValue;
  });
  return [...rows, ...old.filter((r) => !r.enabled)];
};
import { clamp, persisted, Splitter } from "./Resize";
const [navW, setNavW] = persisted("pulse.scriptNavW", 176);
const TABS = ["Params", "Auth", "Headers", "Body", "Scripts", "Docs", "Settings"] as const;
type Tab = (typeof TABS)[number];

export default function RequestPanel() {
  const [tab, setTab] = createSignal<Tab>("Params");
  const [sub, setSub] = createSignal<"pre" | "post">("pre");
  const req = () => currentRequest()!;
  const q = () => query(req().params);
  // Keep the exact text being typed (e.g. a trailing "a=") while it still maps to the same params.
  const [typed, setTyped] = createSignal("");
  const shownUrl = () => {
    const [base, ...rest] = typed().split("?");
    if (typed() && base === req().url && query(parseQuery(rest.join("?"), req().params)) === q()) return typed();
    return q() ? `${req().url}?${q()}` : req().url;
  };
  const onUrl = (v: string) => (setTyped(v), updateRequest((r) => {
    const [base, ...rest] = v.split("?");
    r.url = base;
    if (rest.length || q()) r.params = parseQuery(rest.join("?"), r.params);
  }));
  const [menu, setMenu] = createSignal(false);
  const busy = () => !!sending[key(selected()!)];
  const count = (t: Tab) =>
    t === "Params" ? req().params.filter((x) => x.enabled && x.key).length
    : t === "Headers" ? req().headers.filter((x) => x.enabled && x.key).length
    : t === "Scripts" ? +!!(req().pre_script.trim() || req().post_script.trim()) : t === "Docs" ? +!!req().description?.trim() : 0;

  return (
    <div class="flex flex-col h-full min-h-0">
      <div class="px-5 pt-4 pb-3">
       <div class="relative flex items-stretch h-12 bg-field border border-edge rounded-xl focus-within:border-emerald-500">
        <div class="relative">
          <button class={`flex items-center gap-2 h-full pl-4 pr-3 rounded-l-[11px] font-bold ${METHOD_COLOR[req().method]}`} aria-label="Methode wählen" onClick={() => setMenu(!menu())}>
            <span>{req().method}</span><Ico d={P.down} size={14} sw={2} class="text-mute" />
          </button>
          <Show when={menu()}>
            <div class="fixed inset-0 z-20" onClick={() => setMenu(false)} />
            <div class="absolute z-30 top-[54px] left-0 w-44 p-1.5 flex flex-col gap-px bg-pop border border-edge rounded-xl shadow-2xl">
              <For each={METHODS}>{(m) =>
                <button class={`flex items-center justify-between h-[34px] px-2.5 rounded-[7px] font-semibold text-xs tracking-wide hover:bg-[#352b42] ${METHOD_COLOR[m]}`}
                  classList={{ "bg-[#352b42]": m === req().method }}
                  onClick={() => { setMenu(false); updateRequest((r) => (r.method = m)); }}>
                  {m}<Ico d={P.check} size={14} sw={2.2} class={`text-[#b9a6d1] ${m === req().method ? "" : "opacity-0"}`} />
                </button>}</For>
            </div>
          </Show>
        </div>
        <div class="w-px my-3 bg-edge" />
        <div class="flex-1 min-w-0 px-4 flex items-center [&>div]:!h-auto [&_.cm-editor]:!h-auto">
          {/* re-mounted on request / env change so {{var}} colours refresh */}
          <For each={[key(selected()!)]}>{() =>
            <CodeEditor singleLine value={shownUrl()} vars={knownVars} placeholder="{{baseUrl}}/v1/resource"
              onChange={onUrl} onEnter={send} />}
          </For>
        </div>
        <Show when={busy()} fallback={
          <button class="flex items-center gap-2 m-[5px] px-[18px] rounded-lg bg-emerald-600 hover:bg-[#8a74a0] text-white font-semibold" onClick={send}>
            Send<Ico d={P.send} size={14} sw={2} /></button>}>
          <button class="flex items-center gap-2 m-[5px] px-4 rounded-lg bg-zinc-700 hover:bg-[#ff7a7a33] hover:text-[#ff9a9a]" onClick={cancel}>Cancel<Ico d={P.x} size={14} sw={2} /></button>
        </Show>
       </div>
      </div>

      <div class="flex gap-0.5 px-5 overflow-x-auto border-b border-line">
        <For each={TABS}>{(t) =>
          <button class="flex items-center gap-1.5 h-[38px] px-3 border-b-2 -mb-px" classList={{ "border-emerald-500 text-white font-medium": tab() === t, "border-transparent text-mute hover:text-[#e8e5eb]": tab() !== t }}
            onClick={() => setTab(t)}>{t}{count(t) > 0 && <span class="px-[7px] py-px rounded-full bg-zinc-800 text-[#c9b8e0] text-[11px]">{count(t)}</span>}</button>}
        </For>
      </div>

      <div class="flex-1 min-h-0 overflow-auto">
        <Switch>
          <Match when={tab() === "Params"}>
            <KvTable description rows={req().params} onChange={(rows) => updateRequest((r) => (r.params = rows))} />
          </Match>
          <Match when={tab() === "Headers"}>
            <KvTable suggestHeaders description rows={req().headers} onChange={(rows) => updateRequest((r) => (r.headers = rows))} />
            <DefaultHeaders />
          </Match>
          <Match when={tab() === "Auth"}><AuthTab /></Match>
          <Match when={tab() === "Body"}><BodyTab /></Match>
          <Match when={tab() === "Scripts"}>
            <div class="flex h-full min-h-0">
              <div class="shrink-0 border-r border-line p-2 space-y-1" style={{ width: `${navW()}px` }}>
                <For each={[["pre", "Before request", req().pre_script], ["post", "After response", req().post_script]] as const}>{([k, label, v]) =>
                  <button class="w-full text-left rounded-lg px-2.5 py-1.5 hover:bg-[#262033]" classList={{ "bg-zinc-800 text-white": sub() === k, "text-mute": sub() !== k }}
                    onClick={() => setSub(k)}>{label}{v.trim() && <span class="ml-1 text-emerald-400 text-xs">●</span>}</button>}
                </For>
              </div>
              <Splitter dir="x" onDrag={(d) => setNavW(clamp(navW() + d, 120, 400))} />
              <div class="flex-1 min-w-0">
                <Show when={sub() === "pre"} fallback={
                  <Script value={req().post_script} onChange={(v) => updateRequest((r) => (r.post_script = v))}
                    hint="Läuft nach der Antwort, hier auch Tests mit pm.test. Beispiel: pm.environment.set('token', pm.response.json().token)" />}>
                  <Script value={req().pre_script} onChange={(v) => updateRequest((r) => (r.pre_script = v))}
                    hint="Läuft vor dem Senden. Beispiel: pm.request.headers.set('X-Nonce', pm.crypto.randomHex(16))" />
                </Show>
              </div>
            </div>
          </Match>
          <Match when={tab() === "Docs"}>
            <textarea class="w-full h-full resize-none p-3" placeholder="Beschreibung / Notizen zu diesem Request"
              value={req().description ?? ""} onInput={(e) => updateRequest((r) => (r.description = e.currentTarget.value))} />
          </Match>
          <Match when={tab() === "Settings"}>
            <label class="flex items-center gap-2 p-3 text-sm">Timeout (Sekunden, 0 = keins)
              <input type="number" min="0" class="w-24" placeholder="60" value={req().timeout_secs ?? ""}
                onInput={(e) => updateRequest((r) => { const v = e.currentTarget.value; r.timeout_secs = v === "" ? undefined : Math.max(0, Math.floor(+v)); })} />
            </label>
          </Match>
        </Switch>
      </div>
    </div>
  );
}

export const Script = (p: { value: string; onChange: (v: string) => void; hint: string }) => (
  <div class="flex flex-col h-full">
    <div class="px-3 py-1 text-xs text-zinc-500 flex items-center gap-3">{p.hint}
      <Show when={migrate(p.value) !== p.value}>
        <button class="ml-auto text-emerald-400 hover:text-emerald-300 underline" title="Schreibt responseBody, postman.* und tests[...] auf die pm-API um (Strg+Z macht es rückgängig)"
          onClick={() => p.onChange(migrate(p.value))}>Alte Postman-API migrieren</button>
      </Show></div>
    <div class="flex-1 min-h-0"><CodeEditor lang="js" value={p.value} onChange={p.onChange} /></div>
  </div>
);

export const Field = (p: { label: string; value: string; onInput: (v: string) => void; type?: string }) => (
  <label class="flex items-center gap-3"><span class="w-24 text-zinc-400">{p.label}</span>
    <input class="flex-1" type={p.type} value={p.value} onInput={(e) => p.onInput(e.currentTarget.value)} /></label>
);

const AuthTab = () => <AuthEditor auth={currentRequest()!.auth} set={(a) => updateRequest((r) => (r.auth = a))} inherit />;

/** Auth form shared by requests, folders and the collection. `inherit`: offer "from parent". */
export function AuthEditor(p: { auth: Auth; set: (a: Auth) => void; inherit?: boolean; inheritLabel?: string }) {
  const auth = () => p.auth;
  const set = p.set;
  const type = () => auth().type;
  return (
    <div class="p-3 space-y-3 max-w-xl">
      <select value={type()} onChange={(e) => {
        const t = e.currentTarget.value as Auth["type"];
        set(t === "none" ? { type: "none" } : t === "inherit" ? { type: "inherit" } : t === "bearer" ? { type: "bearer", token: "" }
          : t === "basic" ? { type: "basic", username: "", password: "" }
          : t === "oauth2" ? { type: "oauth2", grant: "client_credentials", token_url: "", client_id: "", client_secret: "", scope: "", username: "", password: "", auth_url: "", redirect_uri: "" }
          : { type: "api_key", key: "", value: "", in_header: true });
      }}>
        <Show when={p.inherit}><option value="inherit">{p.inheritLabel ?? "Von Ordner/Collection erben"}</option></Show>
        <option value="none">Keine Authentifizierung</option><option value="bearer">Bearer Token</option>
        <option value="basic">Basic Auth</option><option value="api_key">API Key</option><option value="oauth2">OAuth 2.0</option>
      </select>
      <Show when={auth().type === "bearer"}>
        <Field label="Token" value={(auth() as any).token} onInput={(token) => set({ type: "bearer", token })} />
      </Show>
      <Show when={auth().type === "basic"}>
        <Field label="Benutzer" value={(auth() as any).username} onInput={(username) => set({ ...(auth() as any), username })} />
        <Field label="Passwort" type="password" value={(auth() as any).password} onInput={(password) => set({ ...(auth() as any), password })} />
      </Show>
      <Show when={auth().type === "api_key"}>
        <Field label="Key" value={(auth() as any).key} onInput={(k) => set({ ...(auth() as any), key: k })} />
        <Field label="Value" value={(auth() as any).value} onInput={(value) => set({ ...(auth() as any), value })} />
        <select value={(auth() as any).in_header ? "h" : "q"} onChange={(e) => set({ ...(auth() as any), in_header: e.currentTarget.value === "h" })}>
          <option value="h">Als Header</option><option value="q">Als Query-Parameter</option>
        </select>
      </Show>
      <Show when={auth().type === "oauth2"}>{(() => {
        const [getting, setGetting] = createSignal(false);
        const [msg, setMsg] = createSignal("");
        const o = () => auth() as Extract<Auth, { type: "oauth2" }>;
        const f = (k: keyof Extract<Auth, { type: "oauth2" }>) => (v: string) => set({ ...o(), [k]: v } as Auth);
        return (<>
          <select value={o().grant} onChange={(e) => set({ ...o(), grant: e.currentTarget.value as Extract<Auth, { type: "oauth2" }>["grant"] })}>
            <option value="client_credentials">Client Credentials</option><option value="password">Password</option><option value="authorization_code">Authorization Code (PKCE)</option>
          </select>
          <Show when={o().grant === "authorization_code"}>
            <Field label="Authorization-URL" value={o().auth_url ?? ""} onInput={f("auth_url")} />
            <Field label="Redirect-URI" value={o().redirect_uri ?? ""} onInput={f("redirect_uri")} />
          </Show>
          <Field label="Token-URL" value={o().token_url} onInput={f("token_url")} />
          <Field label="Client ID" value={o().client_id} onInput={f("client_id")} />
          <Field label="Client Secret" type="password" value={o().client_secret} onInput={f("client_secret")} />
          <Field label="Scope (optional)" value={o().scope} onInput={f("scope")} />
          <Show when={o().grant === "password"}>
            <Field label="Benutzer" value={o().username} onInput={f("username")} />
            <Field label="Passwort" type="password" value={o().password} onInput={f("password")} />
          </Show>
          <Show when={o().grant === "authorization_code"}>
            <div class="flex items-center gap-3 px-3">
              <button class="bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white rounded-lg px-3 py-1.5" disabled={getting()}
                onClick={async () => { setGetting(true); setMsg(""); setMsg(await authorize(o())); setGetting(false); }}>{getting() ? "Warte auf Login …" : "Token holen"}</button>
              <span class="text-xs" classList={{ "text-emerald-400": msg() === "Token erhalten", "text-red-400": msg() !== "Token erhalten" }}>{msg()}</span>
            </div>
            <p class="px-3 text-xs text-zinc-500">Öffnet den Browser zum Login. Die Redirect-URI muss beim Anbieter eingetragen sein (leer = http://127.0.0.1:8765/callback). Das Token wird bei Bedarf per Refresh-Token erneuert.</p>
          </Show>
          <p class="text-xs text-zinc-500">Der Token wird beim Senden geholt, im Speicher gehalten (nicht gespeichert) und als Bearer-Token mitgeschickt. Tipp: Secret als {"{{variable}}"} aus einer Umgebung (Typ Geheim) eintragen, sonst steht es im Klartext in der Collection.</p>
        </>);
      })()}</Show>
      <p class="text-xs text-zinc-500">Variablen wie {"{{token}}"} funktionieren in allen Feldern.</p>
    </div>
  );
}

const BODY_TYPES: [Body["type"], string][] = [["none", "none"], ["form_data", "form-data"], ["url_encoded", "x-www-form-urlencoded"], ["raw", "raw"], ["binary", "binary"], ["graphql", "GraphQL"]];

function BodyTab() {
  const body = () => currentRequest()!.body;
  const set = (b: Body) => updateRequest((r) => (r.body = b));
  const choose = (t: Body["type"]) => set(
    t === "none" ? { type: "none" } : t === "form_data" ? { type: "form_data", fields: [] }
    : t === "url_encoded" ? { type: "url_encoded", fields: [] } : t === "raw" ? { type: "raw", kind: "json", content: "" }
    : t === "binary" ? { type: "binary", path: "" } : { type: "graphql", query: "", variables: "" });
  const b = () => body() as any;
  return (
    <div class="flex flex-col h-full">
      <div class="flex gap-4 px-3 py-2 items-center">
        <For each={BODY_TYPES}>{([t, label]) =>
          <label class="flex items-center gap-1 cursor-pointer"><input type="radio" class="!p-0 accent-emerald-500" checked={body().type === t} onChange={() => choose(t)} />{label}</label>}
        </For>
        <Show when={body().type === "raw"}>
          <select value={b().kind} onChange={(e) => set({ ...b(), kind: e.currentTarget.value as RawKind })}>
            <option value="json">JSON</option><option value="text">Text</option><option value="xml">XML</option>
          </select>
        </Show>
      </div>
      <div class="flex-1 min-h-0 overflow-auto">
        <Switch>
          <Match when={body().type === "none"}><p class="p-3 text-zinc-500">Dieser Request hat keinen Body.</p></Match>
          <Match when={body().type === "url_encoded"}>
            <KvTable rows={b().fields} onChange={(fields) => set({ type: "url_encoded", fields })} />
          </Match>
          <Match when={body().type === "form_data"}>
            <KvTable kinds noSecret
              rows={b().fields.map((f: any) => ({ key: f.key, value: f.value.value, enabled: f.enabled, kind: f.value.type }))}
              onChange={(rows) => set({ type: "form_data", fields: rows.map((r) => ({ key: r.key, enabled: r.enabled, value: { type: r.kind === "file" ? "file" : "text", value: r.value } })) })} />
            <p class="px-3 py-2 text-xs text-zinc-500">Typ „Datei“: Pfad zur Datei (Variablen wie {"{{dir}}"} möglich), wird als multipart-Teil hochgeladen.</p>
          </Match>
          <Match when={body().type === "raw"}>
            <CodeEditor lang={b().kind === "json" ? "json" : "text"} value={b().content} onChange={(content) => set({ ...b(), content })} />
          </Match>
          <Match when={body().type === "binary"}>
            <div class="p-3"><Field label="Dateipfad" value={b().path} onInput={(path) => set({ type: "binary", path })} /></div>
          </Match>
          <Match when={body().type === "graphql"}>
            <div class="grid grid-rows-2 h-full">
              <CodeEditor value={b().query} placeholder="query { … }" onChange={(query) => set({ ...b(), query })} />
              <div class="border-t border-line"><CodeEditor lang="json" value={b().variables} placeholder="Variables (JSON)" onChange={(variables) => set({ ...b(), variables })} /></div>
            </div>
          </Match>
        </Switch>
      </div>
    </div>
  );
}

interface DefaultHeader { name: string; value: string; locked: boolean }

/** Auto-generated headers (Postman-style): shown read-only, switchable; Content-Type follows the Body tab. */
const DefaultHeaders = () => {
  const req = () => currentRequest()!;
  const b = () => req().body;
  const [defaults] = createResource(() => b().type + ((b() as any).kind ?? ""), () => invoke<DefaultHeader[]>("default_headers", { body: b() }));
  const off = (n: string) => req().disabled_defaults?.includes(n.toLowerCase()) ?? false;
  const overridden = (n: string) => req().headers.some((h) => h.enabled && h.key.toLowerCase() === n.toLowerCase());
  const toggle = (n: string, on: boolean) => updateRequest((r) => {
    const rest = (r.disabled_defaults ?? []).filter((x) => x !== n.toLowerCase());
    r.disabled_defaults = on ? rest : [...rest, n.toLowerCase()];
  });
  return (
    <div class="text-xs mt-3 border-t border-zinc-800">
      <div class="px-2 py-1.5 text-zinc-500" title="Diese Header erzeugt PulseRequest automatisch. Abgewählte werden nicht gesendet; ein eigener Header mit gleichem Namen ersetzt sie.">
        Automatisch erzeugt ⓘ
      </div>
      <For each={defaults() ?? []}>{(d) => (
        <div class="grid gap-x-1 items-center px-1 py-1 border-t border-zinc-800 text-zinc-400" style={{ "grid-template-columns": "20px 1fr 2fr" }}
          classList={{ "opacity-50": !d.locked && (off(d.name) || overridden(d.name)) }}>
          <input type="checkbox" class="!p-0 accent-emerald-500" checked={d.locked || (!off(d.name) && !overridden(d.name))}
            disabled={d.locked || overridden(d.name)} title={d.locked ? "Wird vom HTTP-Stack immer gesetzt" : overridden(d.name) ? "Durch eigenen Header ersetzt" : ""}
            onChange={(e) => toggle(d.name, e.currentTarget.checked)} />
          <span class="px-2">{d.name}</span>
          <span class="px-2 truncate" classList={{ italic: d.value.startsWith("<") }}>{d.value}</span>
        </div>)}</For>
    </div>
  );
};
