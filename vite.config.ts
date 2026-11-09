/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { designMockServer } from "./scripts/vite-design-mock";

// https://vite.dev/config/
export default defineConfig(({ mode }) => ({
  // The design mock server runs only with `vite serve`, for `?mock`.
  plugins: [react(), designMockServer()],
  // Prevent vite from obscuring rust errors
  clearScreen: false,
  // Provide NODE_ENV for any dependency that reads it at runtime.
  define: {
    "process.env.NODE_ENV": JSON.stringify(mode),
  },
  server: {
    port: 5173,
    strictPort: true,
    watch: {
      // The Rust crates are not frontend sources. On Windows, cargo locks the
      // files under target/ while it builds, and a watch on them stops Vite.
      ignored: ["**/target/**", "**/src-tauri/**", "**/lmbrain-core/**", "**/lmbrain-mcp/**"],
    },
  },
  build: {
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (
            id.includes("node_modules/react-markdown/") ||
            id.includes("node_modules/remark-") ||
            id.includes("node_modules/rehype-") ||
            id.includes("node_modules/micromark") ||
            id.includes("node_modules/mdast-") ||
            id.includes("node_modules/hast-") ||
            id.includes("node_modules/unist-") ||
            id.includes("node_modules/unified") ||
            id.includes("node_modules/vfile")
          ) {
            return "vendor-markdown";
          }
        },
      },
    },
  },
  test: {
    environment: "jsdom",
    globals: true,
    setupFiles: ["./src/test/setup.ts"],
  },
}));
