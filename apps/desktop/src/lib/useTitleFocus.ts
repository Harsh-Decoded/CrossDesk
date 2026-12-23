import { useEffect } from "react";

const TITLE = "main .title";

/**
 * Gives the keyboard to the title of the page when the button that had it is gone, for example
 * after "Show" or "Back". Otherwise the Tab key would start at the top of the window again, and a
 * screen reader would not tell that another page is there.
 */
export function useTitleFocus() {
  useEffect(() => {
    let lastFocused: Element | null = null;
    const remember = (event: FocusEvent) => {
      lastFocused = event.target instanceof Element ? event.target : null;
    };
    const moveOn = () => {
      const isGone = lastFocused !== null && !lastFocused.isConnected;
      if (!isGone || document.activeElement !== document.body) return;
      document.querySelector<HTMLElement>(TITLE)?.focus({ preventScroll: true });
    };
    const changes = new MutationObserver(moveOn);
    changes.observe(document.body, { childList: true, subtree: true });
    document.addEventListener("focusin", remember);
    return () => {
      changes.disconnect();
      document.removeEventListener("focusin", remember);
    };
  }, []);
}
