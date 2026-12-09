import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

// `npm run dev` proxies the API to the Studio app (`cargo run -- serve` in
// apps/studio-web). `npm run build` writes the editor into that app's
// `public/`, which it serves at `/`.
export default defineConfig({
  plugins: [react()],
  build: {
    outDir: "../studio-web/public",
    emptyOutDir: true,
  },
  server: {
    port: 5173,
    proxy: { "/api": "http://127.0.0.1:8787" },
  },
  test: { environment: "node" },
});
