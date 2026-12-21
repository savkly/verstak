import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  // Vue приходит внутри Milkdown; без флагов он предупреждает в консоли.
  define: {
    __VUE_OPTIONS_API__: "false",
    __VUE_PROD_DEVTOOLS__: "false",
    __VUE_PROD_HYDRATION_MISMATCH_DETAILS__: "false",
  },
  server: { port: 5173, strictPort: true },
  build: { target: "safari17", chunkSizeWarningLimit: 4000 },
  test: { environment: "jsdom", globals: false },
});
