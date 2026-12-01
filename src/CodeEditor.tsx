import { onCleanup, onMount, createEffect, batch } from "solid-js";
import { EditorState, Compartment, type Extension } from "@codemirror/state";
import { EditorView, keymap, lineNumbers, placeholder, Decoration, hoverTooltip, MatchDecorator, ViewPlugin, type DecorationSet, type ViewUpdate } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { closeBrackets, closeBracketsKeymap, autocompletion, type CompletionContext } from "@codemirror/autocomplete";
import { json } from "@codemirror/lang-json";
import { javascript } from "@codemirror/lang-javascript";
import { setVar, varInfo } from "./store";
import { lang as uiLang } from "./i18n";
import { search, searchKeymap } from "@codemirror/search";
import { oneDark } from "@codemirror/theme-one-dark";

// Hover docs for the script API: path (without the pm/pr/postman root) -> [signature, description].
const V = "(key: string)", VS = "(key: string, value: any)";
const API: Record<string, [string, string]> = {
  test: ["(name: string, fn: () => void): void", "Defines a test; a thrown error marks it failed."],
  expect: ["(value: any): Assertion", "Chai-style assertion, e.g. pm.expect(x).to.equal(1)."],
  ...Object.fromEntries(["environment", "globals", "collectionVariables", "variables"].flatMap((o) => [
    [`${o}.get`, [`${V}: any`, `Reads a variable from ${o}.`]],
    [`${o}.set`, [`${VS}: void`, `Writes a variable to ${o}.`]],
    [`${o}.unset`, [`${V}: void`, `Removes a variable from ${o}.`]],
    [`${o}.has`, [`${V}: boolean`, `Whether the variable exists in ${o}.`]],
    [`${o}.toObject`, ["(): object", `All variables of ${o} as an object.`]],
  ])),
  "request.url": ["(property) string", "Request URL; assignable."],
  "request.method": ["(property) string", "HTTP method of the request."],
  "request.headers": ["(property) HeaderList", "Request headers."],
  "request.headers.get": ["(name: string): string | undefined", "Value of a request header (case-insensitive)."],
  "request.headers.has": ["(name: string): boolean", "Whether the request header exists."],
  "request.headers.add": ["(name: string, value: string): void", "Appends a request header."],
  "request.headers.set": ["(name: string, value: string): void", "Replaces a request header."],
  "request.headers.upsert": ["(header: { key: string; value: string }): void", "Replaces or adds a request header."],
  "request.headers.remove": ["(name: string): void", "Removes a request header."],
  "request.headers.toObject": ["(): object", "Request headers as an object."],
  "response.code": ["(property) number", "HTTP status code."],
  "response.status": ["(property) string", "HTTP status text."],
  "response.responseTime": ["(property) number", "Response time in ms."],
  "response.headers.get": ["(name: string): string | undefined", "Value of a response header (case-insensitive)."],
  "response.text": ["(): string", "Response body as text."],
  "response.json": ["(): any", "Response body parsed as JSON."],
  "response.to.have.status": ["(code: number | string): void", "Asserts the status code or text."],
  "response.to.have.header": ["(name: string): void", "Asserts that the response has a header."],
  "response.to.be.ok": ["(property) assertion", "Asserts a 2xx status."],
  "crypto.randomHex": ["(bytes: number): string", "Random bytes as hex."],
  "crypto.randomBytes": ["(bytes: number): number[]", "Random bytes."],
  "crypto.sha256": ["(data: string): string", "SHA-256 as hex."],
  "crypto.sha256Base64": ["(data: string): string", "SHA-256 as Base64."],
  "crypto.base64": ["(data: string): string", "Base64 encoding."],
  "crypto.rsaSignSha256": ["(pem: string, data: string): string", "RSA-SHA256 signature (PKCS#1 v1.5, Base64) with a PEM private key."],
};
const GLOBALS: Record<string, [string, string]> = {
  pm: ["(const) pm: PulseApi", "Script API (alias: pr)."],
  pr: ["(const) pr: PulseApi", "Script API (alias of pm)."],
  console: ["(const) console", "log, info, warn, error."],
};
for (const l of ["log", "info", "warn", "error"]) API[`console.${l}`] = ["(...args: any[]): void", "Writes to the console output."];

/** Completes pm./pr./postman. paths and the global names from the API table. */
function apiComplete(c: CompletionContext) {
  const m = c.matchBefore(/[A-Za-z_$][\w$]*(?:\.[\w$]*)*/);
  if (!m || (m.from === m.to && !c.explicit)) return null;
  const parts = m.text.split("."), last = parts.pop()!, from = m.to - last.length;
  if (!parts.length) {
    return { from, options: Object.entries(GLOBALS).map(([label, [, detail]]) => ({ label, detail, type: "variable" })).concat([{ label: "postman", detail: "Script API (legacy alias).", type: "variable" }]) };
  }
  if (!(parts[0] in GLOBALS) && parts[0] !== "postman") return null;
  const prefix = parts.slice(1).join("."), seen = new Map<string, { label: string; detail: string; type: string }>();
  const src = parts[0] === "console" ? Object.keys(API).filter((k) => k.startsWith("console.")).map((k) => k.slice(8)) : Object.keys(API);
  for (const k of src) {
    if (parts[0] === "console" ? false : prefix && !k.startsWith(prefix + ".")) continue;
    const rest = parts[0] === "console" ? k : prefix ? k.slice(prefix.length + 1) : k;
    const name = rest.split(".")[0];
    if (!seen.has(name)) seen.set(name, { label: name, detail: rest === name ? API[(parts[0] === "console" ? "console." : prefix ? prefix + "." : "") + name][0] : "", type: rest === name ? (API[(prefix ? prefix + "." : "") + name]?.[0].startsWith("(property)") ? "property" : "method") : "namespace" });
  }
  return { from, options: [...seen.values()] };
}

const kind = (sig: string) => (sig.startsWith("(property)") || sig.startsWith("(const)") ? "" : "(method) ");
function apiHover() {
  return hoverTooltip((v, pos) => {
    const line = v.state.doc.lineAt(pos);
    const re = /[A-Za-z_$][\w$]*(?:\s*\.\s*[A-Za-z_$][\w$]*)*/g;
    for (let m; (m = re.exec(line.text)); ) {
      const from = line.from + m.index, parts = m[0].split(/\s*\.\s*/);
      if (pos < from || pos > from + m[0].length) continue;
      // Number of path segments up to and including the hovered one.
      let end = from, n = 0;
      for (const seg of parts) { end = v.state.doc.sliceString(end, line.to).indexOf(seg) + end + seg.length; n++; if (pos <= end) break; }
      const path = parts.slice(0, n);
      const root = path[0];
      const hit = n === 1 ? GLOBALS[root] : root in GLOBALS || root === "postman" ? API[path.slice(1).join(".")] : undefined;
      if (!hit) return null;
      const name = path.join(".");
      return {
        pos: from, end, above: true,
        create() {
          const dom = document.createElement("div");
          dom.className = "cm-api-hover";
          const sig = document.createElement("code");
          sig.textContent = n === 1 ? hit[0] : `${kind(hit[0])}${name}${hit[0]}`;
          const d = document.createElement("div");
          d.textContent = hit[1];
          dom.append(sig, d);
          return { dom };
        },
      };
    }
    return null;
  });
}

/** Hover on {{name}}: shows the resolved value and where it comes from. */
function varHover(info: (n: string) => { value: string; source: string; secret: boolean } | undefined) {
  return hoverTooltip((v, pos) => {
    const line = v.state.doc.lineAt(pos);
    const re = /\{\{\s*([^}]+?)\s*\}\}/g;
    for (let m; (m = re.exec(line.text)); ) {
      const from = line.from + m.index, end = from + m[0].length;
      if (pos < from || pos > end) continue;
      const i = info(m[1]);
      return {
        pos: from, end, above: true,
        create() {
          const dom = document.createElement("div");
          dom.className = "cm-api-hover";
          // Editable: typing overrides the variable's value right away.
          const val = document.createElement("input");
          val.type = i?.secret ? "password" : "text";
          val.value = i?.value ?? "";
          val.placeholder = i ? "" : "(not defined)";
          val.oninput = () => setVar(m[1], val.value);
          val.onkeydown = (e) => e.stopPropagation();
          const src = document.createElement("div");
          src.textContent = i?.source ?? "";
          dom.append(val, src);
          return { dom };
        },
      };
    }
    return null;
  });
}

export type Lang = "json" | "js" | "text";
const langExt = (l: Lang): Extension => (l === "json" ? json() : l === "js" ? javascript() : []);

/** Highlights {{name}}: green if defined in `known()`, red otherwise. */
function varHighlighter(known: () => Set<string>): Extension {
  const mk = () =>
    new MatchDecorator({
      regexp: /\{\{\s*([^}]+?)\s*\}\}/g,
      decoration: (m) => Decoration.mark({ class: known().has(m[1]) ? "var-ok" : "var-missing" }),
    });
  let deco = mk();
  return ViewPlugin.fromClass(
    class {
      decorations: DecorationSet;
      constructor(v: EditorView) { this.decorations = deco.createDeco(v); }
      update(u: ViewUpdate) { this.decorations = deco.updateDeco(u, this.decorations); }
    },
    { decorations: (p) => p.decorations },
  );
}

interface Props {
  value: string;
  onChange?: (v: string) => void;
  lang?: Lang;
  readOnly?: boolean;
  /** Single-line editor (URL bar); Enter calls onEnter. */
  singleLine?: boolean;
  onEnter?: () => void;
  placeholder?: string;
  /** Known variable names, enables {{var}} highlighting. */
  vars?: () => Set<string>;
  lineNumbers?: boolean;
}

// shortcut: search panel language is fixed when the editor mounts, a language switch applies to editors opened afterwards
const DE_SEARCH = { Find: "Suchen", Replace: "Ersetzen", next: "Weiter", previous: "Zurück", all: "Alle", "match case": "Groß/Klein", regexp: "Regex", "by word": "Ganzes Wort", replace: "Ersetzen", "replace all": "Alle ersetzen", close: "Schließen" };

export default function CodeEditor(p: Props) {
  let host!: HTMLDivElement;
  let view: EditorView;
  const lang = new Compartment();

  onMount(() => {
    const ext: Extension[] = [
      oneDark, history(), lang.of(langExt(p.lang ?? "text")), ...(p.lang === "js" ? [apiHover(), autocompletion({ override: [apiComplete] })] : []),
      ...(p.readOnly ? [] : [closeBrackets()]),
      ...(p.singleLine ? [] : [search({ top: true }), ...(uiLang() === "de" ? [EditorState.phrases.of(DE_SEARCH)] : [])]),
      keymap.of([
        ...(p.singleLine ? [] : searchKeymap),
        ...(p.singleLine ? [{ key: "Enter", run: () => (p.onEnter?.(), true) }] : []),
        ...closeBracketsKeymap, ...defaultKeymap, ...historyKeymap,
      ]),
      EditorView.updateListener.of((u) => u.docChanged && batch(() => p.onChange?.(u.state.doc.toString()))),
      EditorState.readOnly.of(!!p.readOnly),
      EditorView.editable.of(!p.readOnly),
    ];
    if (!p.singleLine && p.lineNumbers !== false) ext.push(lineNumbers());
    if (p.singleLine) ext.push(EditorState.transactionFilter.of((tr) => (tr.newDoc.lines > 1 ? [] : tr)));
    else ext.push(EditorView.lineWrapping);
    if (p.placeholder) ext.push(placeholder(p.placeholder));
    if (p.vars) ext.push(varHighlighter(p.vars), varHover(varInfo));
    view = new EditorView({ parent: host, state: EditorState.create({ doc: p.value, extensions: ext }) });
  });
  onCleanup(() => view?.destroy());

  // External value changes (switching request, response arrives).
  createEffect(() => {
    const v = p.value;
    const cur = view?.state.doc.toString();
    if (view && v !== cur) {
      // Replace only the differing middle so the caret/selection stays put (a full replace jumps it to the start).
      let a = 0, b = cur.length, c = v.length;
      while (a < b && a < c && cur[a] === v[a]) a++;
      while (b > a && c > a && cur[b - 1] === v[c - 1]) { b--; c--; }
      view.dispatch({ changes: { from: a, to: b, insert: v.slice(a, c) } });
    }
  });
  createEffect(() => {
    const l = p.lang ?? "text";
    view?.dispatch({ effects: lang.reconfigure(langExt(l)) });
  });
  return <div ref={host} class="h-full w-full overflow-hidden" />;
}
