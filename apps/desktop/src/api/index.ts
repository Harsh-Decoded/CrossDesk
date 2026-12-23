import { createContext, useContext } from "react";

import type { Backend } from "./backend";

export const BackendContext = createContext<Backend | null>(null);

/** The core this page talks to: Tauri in the app, samples in a browser and in tests. */
export function useBackend(): Backend {
  const backend = useContext(BackendContext);
  if (!backend) throw new Error("BackendContext is missing");
  return backend;
}

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** The text of an error from the core. It is written for the person who reads it. */
export function errorText(error: unknown): string {
  if (typeof error === "string") return error;
  return error instanceof Error ? error.message : "Something went wrong. Try again.";
}

export type { Backend };
