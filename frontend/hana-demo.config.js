import { svelte, vitePreprocess } from "@sveltejs/vite-plugin-svelte";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// The package has no node_modules of its own: take Svelte from this folder.
const svelteFromHere = {
  name: "svelte-from-frontend",
  enforce: "pre",
  /** @this {any} @param {string} source */
  resolveId(source) {
    if (source === "svelte" || source.startsWith("svelte/")) {
      return this.resolve(source, fileURLToPath(import.meta.url), { skipSelf: true });
    }
  },
};

// The widget of packages/hana-ui with a pretend bridge: no CABook code, no backend.
export default defineConfig({
  root: fileURLToPath(new URL("../packages/hana-ui/demo", import.meta.url)),
  plugins: [svelteFromHere, svelte({ configFile: false, preprocess: vitePreprocess() })],
  server: { port: 1430, host: "127.0.0.1", fs: { allow: [".."] } },
  build: { outDir: fileURLToPath(new URL("./node_modules/.hana-demo", import.meta.url)), emptyOutDir: true },
});
