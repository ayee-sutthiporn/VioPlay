import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { resolve } from "node:path";

export default defineConfig({
  plugins: [svelte()],
  // the tests read the program's messages, which live beside the pages
  server: { fs: { allow: [".."] } },
  build: { rollupOptions: { input: { main: resolve(__dirname, "index.html"), blank: resolve(__dirname, "blank.html") } } },
});
