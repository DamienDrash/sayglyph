import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { resolve } from "node:path";

// Tauri expects a fixed port and no clearing of its console output.
// Two pages: the app window (`main`, index.html) and the recording pill
// (`overlay`, overlay.html).
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, host: "localhost" },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: {
    target: "es2022",
    outDir: "dist",
    sourcemap: false,
    // No inlined assets: keeps everything a plain file under the strict CSP.
    assetsInlineLimit: 0,
    rollupOptions: {
      input: {
        main: resolve(import.meta.dirname, "index.html"),
        overlay: resolve(import.meta.dirname, "overlay.html"),
      },
      output: {
        manualChunks(id) {
          const m = id.match(/\/locales\/(\w+)\.json$/);
          return m ? `locale-${m[1]}` : undefined;
        },
      },
    },
  },
});
