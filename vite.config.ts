import { defineConfig } from "vite";
import solid from "vite-plugin-solid";
import tailwind from "@tailwindcss/vite";
import pkg from "./package.json";

export default defineConfig({
  plugins: [solid(), tailwind()],
  clearScreen: false,
  define: { __APP_VERSION__: JSON.stringify(pkg.version) },
  build: {
    rollupOptions: {
      input: ["index.html", "splash.html"],
      output: {
        manualChunks: (id) =>
          id.includes("node_modules/@codemirror/") || id.includes("node_modules/@lezer/") ? "codemirror" : undefined,
      },
    },
  },
  // Cargo writes to ./target (workspace root); watching it crashes Vite on Windows (EBUSY).
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/target/**", "**/src-tauri/**", "**/crates/**"] } },
});
