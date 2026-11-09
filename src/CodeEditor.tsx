import { onCleanup, onMount, createEffect } from "solid-js";
import { EditorState, Compartment, type Extension } from "@codemirror/state";
import { EditorView, keymap, lineNumbers, placeholder, Decoration, MatchDecorator, ViewPlugin, type DecorationSet, type ViewUpdate } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { json } from "@codemirror/lang-json";
import { javascript } from "@codemirror/lang-javascript";
import { oneDark } from "@codemirror/theme-one-dark";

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

export default function CodeEditor(p: Props) {
  let host!: HTMLDivElement;
  let view: EditorView;
  const lang = new Compartment();

  onMount(() => {
    const ext: Extension[] = [
      oneDark, history(), lang.of(langExt(p.lang ?? "text")),
      keymap.of([
        ...(p.singleLine ? [{ key: "Enter", run: () => (p.onEnter?.(), true) }] : []),
        ...defaultKeymap, ...historyKeymap,
      ]),
      EditorView.updateListener.of((u) => u.docChanged && p.onChange?.(u.state.doc.toString())),
      EditorState.readOnly.of(!!p.readOnly),
      EditorView.editable.of(!p.readOnly),
    ];
    if (!p.singleLine && p.lineNumbers !== false) ext.push(lineNumbers());
    if (p.singleLine) ext.push(EditorState.transactionFilter.of((tr) => (tr.newDoc.lines > 1 ? [] : tr)));
    else ext.push(EditorView.lineWrapping);
    if (p.placeholder) ext.push(placeholder(p.placeholder));
    if (p.vars) ext.push(varHighlighter(p.vars));
    view = new EditorView({ parent: host, state: EditorState.create({ doc: p.value, extensions: ext }) });
  });
  onCleanup(() => view?.destroy());

  // External value changes (switching request, response arrives).
  createEffect(() => {
    const v = p.value;
    if (view && v !== view.state.doc.toString())
      view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: v } });
  });
  createEffect(() => {
    const l = p.lang ?? "text";
    view?.dispatch({ effects: lang.reconfigure(langExt(l)) });
  });
  return <div ref={host} class="h-full w-full overflow-hidden" />;
}
