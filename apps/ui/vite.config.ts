import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vitest/config";

const local = (path: string) => fileURLToPath(new URL(path, import.meta.url));

/** The page may load only its own files. The window gets the same rule from tauri.conf.json. */
const pageRules =
  "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; style-src 'self'; " +
  "img-src 'self' data:; font-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'";

const contentSecurityPolicy: Plugin = {
  name: "content-security-policy",
  apply: "build",
  transformIndexHtml: () => [
    {
      tag: "meta",
      attrs: { "http-equiv": "Content-Security-Policy", content: pageRules },
      injectTo: "head-prepend",
    },
  ],
};

// One interface, two homes. The mode picks which engine is built in, so the window does not
// carry the WebAssembly and the page does not carry the code of the window.
export default defineConfig(({ mode }) => {
  const home = mode === "window" ? "window" : "page";
  return {
    base: "./",
    clearScreen: false,
    plugins: [react(), ...(home === "page" ? [contentSecurityPolicy] : [])],
    resolve: { alias: { "#engine": local(`./src/engine/${home}.ts`) } },
    server: { host: "127.0.0.1", port: 1430, strictPort: true },
    preview: { host: "127.0.0.1", port: 1431, strictPort: true },
    worker: { format: "es" },
    build: { outDir: local(`./dist/${home}`), emptyOutDir: true, target: "es2023" },
    test: { include: ["test/**/*.test.{ts,tsx}"] },
  };
});
