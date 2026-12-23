import "./styles/app.css";

import { StrictMode, type ReactNode } from "react";
import { createRoot } from "react-dom/client";

import { BackendContext, isTauri, type Backend } from "./api";
import { currentWindow, isSessionWindow } from "./api/appWindow";
import { tauriBackend } from "./api/tauriBackend";
import { MainWindow } from "./features/main/MainWindow";
import { SessionWindow } from "./features/session/SessionWindow";
import { StartProblem } from "./features/StartProblem";
import { hideWebMenu } from "./lib/hideWebMenu";
import { StartContext } from "./look";
import { PageLook } from "./look/applyLook";
import { loadFonts } from "./look/loadFonts";
import { takeOverOldTheme } from "./look/oldTheme";

const HEARTBEAT_MS = 1000;

/** The core in the app. While developing in a browser: samples, which are not part of a release. */
async function openBackend(): Promise<Backend> {
  if (import.meta.env.DEV && !isTauri()) {
    const { browserBackend } = await import("./api/browserBackend");
    return browserBackend(new URLSearchParams(window.location.search));
  }
  return tauriBackend;
}

function page(problem: string | null): ReactNode {
  if (problem) return <StartProblem text={problem} />;
  return isSessionWindow() ? <SessionWindow /> : <MainWindow />;
}

async function run() {
  hideWebMenu();
  const backend = await openBackend();
  setInterval(() => void backend.heartbeat().catch(() => undefined), HEARTBEAT_MS);

  const start = await backend.getStart();
  const look = new PageLook(start.look);
  look.apply(await takeOverOldTheme(backend, start));
  void backend.onThemeChanged((theme) => look.apply(theme));
  void loadFonts(backend, start.fonts);
  if (!isSessionWindow()) void currentWindow().setTitle(start.look.company);

  const root = document.getElementById("root");
  if (!root) return;
  createRoot(root).render(
    <StrictMode>
      <BackendContext.Provider value={backend}>
        <StartContext.Provider value={start}>{page(start.problem)}</StartContext.Provider>
      </BackendContext.Provider>
    </StrictMode>,
  );
}

void run();
