import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Keep the large third party libraries in their own chunks so the initial
// application code stays small and the heavy parts load on demand.
function manualChunks(id: string): string | undefined {
  if (!id.includes("node_modules")) return undefined;
  if (id.includes("monaco-editor")) return "monaco";
  if (id.includes("echarts") || id.includes("zrender")) return "charts";
  if (id.includes("cytoscape") || id.includes("elkjs")) return "graph";
  if (id.includes("react-dom") || id.includes("react/") || id.includes("scheduler")) return "react";
  return "vendor";
}

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  resolve: {
    alias: {
      // elkjs requires the Node-only "web-worker" package; a browser build does
      // not need it and must not leave an unresolvable bare import behind.
      "web-worker": fileURLToPath(new URL("./src/web-worker-shim.ts", import.meta.url)),
    },
  },
  build: {
    outDir: "dist",
    target: "chrome110",
    sourcemap: false,
    chunkSizeWarningLimit: 1200,
    rollupOptions: { output: { manualChunks } },
  },
});
