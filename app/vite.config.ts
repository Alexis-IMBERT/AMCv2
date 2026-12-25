import { readFileSync } from "node:fs";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [svelte()],
  define: {
    __VERSION__: JSON.stringify(readFileSync(new URL("../version.txt", import.meta.url), "utf8").trim()),
  },
  clearScreen: false,
  server: { port: 1420, strictPort: true },
});
