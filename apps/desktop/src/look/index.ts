import { createContext, useContext } from "react";

import type { Start } from "../api/types";

export const StartContext = createContext<Start | null>(null);

/** The brand, the shared texts and what this computer can do. They never change while it runs. */
export function useStart(): Start {
  const start = useContext(StartContext);
  if (!start) throw new Error("StartContext is missing");
  return start;
}
