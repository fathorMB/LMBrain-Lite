import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles/global.css";
import App from "./App.tsx";
import { installMotion } from "./components/Viz/motion";

async function boot() {
  // Dev-only: `?mock` exercises the UI in a plain browser with sample data.
  const params = new URLSearchParams(window.location.search);
  // Keeps <html data-motion> current: the stylesheet reads it for the durations.
  installMotion();
  if (import.meta.env.DEV && params.has("mock")) {
    const { installMockIpc } = await import("./dev/mockIpc");
    installMockIpc();
    // Dev-only: `?mock&viz` shows the shared visual components in each state.
    if (params.has("viz")) {
      const { VizStories } = await import("./dev/VizStories");
      createRoot(document.getElementById("root")!).render(
        <StrictMode>
          <VizStories />
        </StrictMode>,
      );
      return;
    }
  }
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}

void boot();
