import "@fontsource-variable/archivo/standard.css";
import "./styles/app.css";

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import { BackendContext, isTauri } from "./api";
import { createMockBackend } from "./api/mockBackend";
import { tauriBackend } from "./api/tauriBackend";

function chooseBackend() {
  if (isTauri()) return tauriBackend;
  // Browser preview: a mock core. `window.crossdeskDemo` triggers sample events.
  const mock = createMockBackend();
  Object.assign(window, { crossdeskDemo: mock.simulate });
  return mock.backend;
}

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <BackendContext.Provider value={chooseBackend()}>
        <App />
      </BackendContext.Provider>
    </StrictMode>,
  );
}
