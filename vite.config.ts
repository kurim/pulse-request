import { defineConfig } from "vite";
import solid from "vite-plugin-solid";
import tailwind from "@tailwindcss/vite";

export default defineConfig({
  plugins: [solid(), tailwind()],
  clearScreen: false,
  build: { rollupOptions: { input: ["index.html", "splash.html"] } },
  // Cargo writes to ./target (workspace root); watching it crashes Vite on Windows (EBUSY).
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/target/**", "**/src-tauri/**", "**/crates/**"] } },
});
