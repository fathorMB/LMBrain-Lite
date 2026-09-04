import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles/global.css";
import App from "./App.tsx";

async function boot() {
  // Dev-only: `?mock` exercises the UI in a plain browser with sample data.
  if (import.meta.env.DEV && new URLSearchParams(window.location.search).has("mock")) {
    const { installMockIpc } = await import("./dev/mockIpc");
    installMockIpc();
  }
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}

void boot();
