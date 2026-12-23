import { useCallback, useState } from "react";

import { errorText } from "../api";

/** Runs something in the core and keeps the line that says what went wrong. */
export function useAction() {
  const [problem, setProblem] = useState<string | null>(null);
  const run = useCallback(async (action: () => Promise<unknown>): Promise<boolean> => {
    setProblem(null);
    try {
      await action();
      return true;
    } catch (error) {
      setProblem(errorText(error));
      return false;
    }
  }, []);
  return { problem, run };
}
