import { useCallback, useRef, useState } from "react";

import { errorText } from "../api";

/**
 * Runs something in the core and keeps the line that says what went wrong.
 *
 * A second click while the same thing is running does nothing. `what` tells several things apart
 * that one page can do at the same time, for example the ID of the device it is about.
 */
export function useAction() {
  const [problem, setProblem] = useState<string | null>(null);
  const running = useRef(new Set<string>());

  const run = useCallback(
    async (action: () => Promise<unknown>, what = "the only one"): Promise<boolean> => {
      if (running.current.has(what)) return false;
      running.current.add(what);
      setProblem(null);
      try {
        await action();
        return true;
      } catch (error) {
        setProblem(errorText(error));
        return false;
      } finally {
        running.current.delete(what);
      }
    },
    [],
  );
  const clearProblem = useCallback(() => setProblem(null), []);

  return { problem, clearProblem, run };
}
