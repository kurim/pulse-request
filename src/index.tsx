import { render } from "solid-js/web";
import App from "./App";
import "./index.css";

render(() => <App />, document.getElementById("root")!);

// Release builds: hide the WebView's own menu (Back, Reload, Inspect ...), but keep
// Cut/Copy/Paste in text fields and the CodeMirror editors.
if (import.meta.env.PROD) {
  addEventListener("contextmenu", (e) => {
    if (!(e.target as HTMLElement).closest("input, textarea, .cm-content")) e.preventDefault();
  });
}
