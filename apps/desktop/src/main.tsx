import "@fontsource-variable/archivo/standard.css";
import "./styles/app.css";

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import { BackendContext, isTauri, type Backend } from "./api";
import { isSessionWindow } from "./api/appWindow";
import { createMockBackend } from "./api/mockBackend";
import { tauriBackend } from "./api/tauriBackend";
import type { AuthMethod } from "./api/types";
import { SessionWindow } from "./features/session/SessionWindow";
import { applyTheme, followThemeChanges, loadTheme } from "./lib/theme";

const HEARTBEAT_MS = 1000;

/** Browser preview: a mock core. A session "window" is a new tab with ?window=session. */
function previewBackend(): Backend {
  const params = new URLSearchParams(window.location.search);
  const mock = createMockBackend({
    pending: {
      address: params.get("address") ?? "Front desk PC",
      method: (params.get("method") as AuthMethod | null) ?? "attended",
      remember: false,
    },
    onOpenSession: (request) => {
      const query = new URLSearchParams({
        window: "session",
        address: request.address,
        method: request.method,
      });
      window.open(`?${query.toString()}`, "_blank");
    },
  });
  // `window.crossdeskDemo` triggers sample events.
  Object.assign(window, { crossdeskDemo: mock.simulate });
  return mock.backend;
}

const backend = isTauri() ? tauriBackend : previewBackend();
applyTheme(loadTheme());
followThemeChanges();
setInterval(() => void backend.heartbeat().catch(() => undefined), HEARTBEAT_MS);

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <BackendContext.Provider value={backend}>
        {isSessionWindow() ? <SessionWindow /> : <App />}
      </BackendContext.Provider>
    </StrictMode>,
  );
}
