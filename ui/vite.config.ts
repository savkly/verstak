import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: { target: "safari17", chunkSizeWarningLimit: 4000 },
  test: { environment: "jsdom", globals: false },
});
