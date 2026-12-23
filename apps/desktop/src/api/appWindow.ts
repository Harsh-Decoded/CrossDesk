import { getCurrentWindow } from "@tauri-apps/api/window";

import type { Unsubscribe } from "./backend";
import { isTauri } from "./index";

/** The window this page lives in: our own title bar drives it. */
export interface AppWindow {
  minimize(): Promise<void>;
  toggleMaximize(): Promise<void>;
  isMaximized(): Promise<boolean>;
  /** Also when the window comes back from the task bar with the size that it had. */
  onResized(listener: () => void): Promise<Unsubscribe>;
  close(): Promise<void>;
  setFullscreen(on: boolean): Promise<void>;
  setTitle(title: string): Promise<void>;
}

const SESSION_PREFIX = "session-";

const tauriWindow: AppWindow = {
  minimize: () => getCurrentWindow().minimize(),
  toggleMaximize: () => getCurrentWindow().toggleMaximize(),
  isMaximized: () => getCurrentWindow().isMaximized(),
  onResized: (listener) => getCurrentWindow().onResized(listener),
  close: () => getCurrentWindow().close(),
  setFullscreen: (on) => getCurrentWindow().setFullscreen(on),
  setTitle: (title) => getCurrentWindow().setTitle(title),
};

/** In a plain browser (preview and tests) the page is the window. */
const browserWindow: AppWindow = {
  minimize: async () => {},
  toggleMaximize: async () => {},
  isMaximized: async () => false,
  onResized: async () => () => {},
  close: async () => window.close(),
  setFullscreen: async (on) => {
    if (on && !document.fullscreenElement) await document.documentElement.requestFullscreen?.();
    if (!on && document.fullscreenElement) await document.exitFullscreen();
  },
  setTitle: async (title) => {
    document.title = title;
  },
};

export function currentWindow(): AppWindow {
  return isTauri() ? tauriWindow : browserWindow;
}

/** Session windows show one remote screen; the main window shows everything else. */
export function isSessionWindow(): boolean {
  if (isTauri()) return getCurrentWindow().label.startsWith(SESSION_PREFIX);
  return new URLSearchParams(window.location.search).get("window") === "session";
}
