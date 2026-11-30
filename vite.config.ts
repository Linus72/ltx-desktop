import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import pkg from "./package.json" with { type: "json" };
import { readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import type { Plugin } from "vite";

function coinIcons(): Plugin {
  const id = "virtual:coin-icons";
  const rid = "\0" + id;
  return {
    name: "ltx-coin-icons",
    resolveId: (s) => (s === id ? rid : undefined),
    load(s) {
      if (s !== rid) return;
      const dir = resolve("node_modules/@web3icons/core/dist/svgs/tokens/branded");
      const map: Record<string, string> = {};
      for (const f of readdirSync(dir)) {
        if (!f.endsWith(".svg.js")) continue;
        const m = readFileSync(join(dir, f), "utf8").match(/'([\s\S]*)'/);
        if (!m) continue;
        map[f.slice(0, -7)] = m[1]!.replace(/\\n\s*/g, "").replace(' class="web3icons"', "");
      }
      return `export default ${JSON.stringify(map)};`;
    },
  };
}

export default defineConfig({
  plugins: [react(), tailwindcss(), coinIcons()],
  clearScreen: false,
  define: { __APP_VERSION__: JSON.stringify(pkg.version) },
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: {
    target: "safari16",
    sourcemap: false,
  },
});
