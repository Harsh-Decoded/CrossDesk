import { createContext, useContext } from "react";

import type { Backend } from "./backend";

export const BackendContext = createContext<Backend | null>(null);

/** The backend the app was started with (Tauri in the app, a mock in the browser). */
export function useBackend(): Backend {
  const backend = useContext(BackendContext);
  if (!backend) throw new Error("BackendContext is missing");
  return backend;
}

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export type { Backend };
