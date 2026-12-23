import { useEffect, useState } from "react";

import { currentWindow } from "../api/appWindow";

/**
 * Whether the window fills the screen, however that happened: with its button, with a double click
 * on the title bar or with keys of the system.
 */
export function useIsMaximized(): boolean {
  const [isMaximized, setIsMaximized] = useState(false);

  useEffect(() => {
    let newest = 0;
    const ask = async () => {
      newest += 1;
      const mine = newest;
      const answer = await currentWindow()
        .isMaximized()
        .catch(() => false);
      // While someone drags the edge there are many questions, and an old answer can come late.
      if (mine === newest) setIsMaximized(answer);
    };
    void ask();
    window.addEventListener("resize", ask);
    // While a maximised window is minimised, Windows says that it is not maximised. When it comes
    // back, the page has the same size as before and gets no event of its own.
    const listening = currentWindow().onResized(ask);
    return () => {
      window.removeEventListener("resize", ask);
      void listening.then((unsubscribe) => unsubscribe());
    };
  }, []);

  return isMaximized;
}
