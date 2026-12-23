import { useEffect, useState } from "react";

import { currentWindow } from "../api/appWindow";
import { useIsMaximized } from "../lib/useIsMaximized";

const ONE_WINDOW = "M1.5 1.5h9v9h-9z";
/** One behind the other. */
const TWO_WINDOWS = "M3.5 3.5V1.5h7v7h-2M1.5 3.5h7v7h-7z";

interface WindowButtonProps {
  name: string;
  path: string;
  isClose?: boolean;
  onClick: () => void;
}

function WindowButton({ name, path, isClose = false, onClick }: WindowButtonProps) {
  return (
    <button
      type="button"
      className={isClose ? "window-button window-button--close" : "window-button"}
      aria-label={name}
      // As in every title bar, a click does not take the focus from where someone types.
      onMouseDown={(event) => event.preventDefault()}
      onClick={onClick}
    >
      <svg
        width="12"
        height="12"
        viewBox="0 0 12 12"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.1"
        aria-hidden="true"
      >
        <path d={path} />
      </svg>
    </button>
  );
}

/**
 * Whether the mouse is on the buttons. `:hover` alone is not enough: it stays on when a click hides
 * the window under the mouse, and Close would still be red when the window comes back.
 */
function useHasMouse() {
  const [hasMouse, setHasMouse] = useState(false);
  useEffect(() => {
    const forget = () => setHasMouse(false);
    window.addEventListener("blur", forget);
    return () => window.removeEventListener("blur", forget);
  }, []);
  return {
    hasMouse,
    onPointerMove: () => setHasMouse(true),
    onPointerLeave: () => setHasMouse(false),
  };
}

/**
 * Minimise, maximise or restore, and close. The app draws its own title bar; if a page stops
 * responding, the app brings back the one of the system.
 */
export function WindowButtons() {
  const appWindow = currentWindow();
  const isMaximized = useIsMaximized();
  const { hasMouse, ...mouseEvents } = useHasMouse();
  return (
    <div
      className={hasMouse ? "window-buttons window-buttons--lit" : "window-buttons"}
      {...mouseEvents}
    >
      <WindowButton name="Minimise" path="M1 6.5h10" onClick={() => void appWindow.minimize()} />
      <WindowButton
        name={isMaximized ? "Restore" : "Maximise"}
        path={isMaximized ? TWO_WINDOWS : ONE_WINDOW}
        onClick={() => void appWindow.toggleMaximize()}
      />
      <WindowButton
        name="Close"
        path="M1 1l10 10M11 1L1 11"
        isClose
        onClick={() => void appWindow.close()}
      />
    </div>
  );
}
