import { Minus, Square, X } from "lucide-react";
import type { ReactNode } from "react";

import { currentWindow } from "../api/appWindow";

interface TitleBarProps {
  title: ReactNode;
  /** Extra controls shown between the title and the window buttons. */
  children?: ReactNode;
}

/**
 * Our own title bar. Drag it to move the window, double-click it to maximize.
 * If the page ever stops responding, the app brings back the system title bar.
 */
export function TitleBar({ title, children }: TitleBarProps) {
  const appWindow = currentWindow();
  return (
    <header className="titlebar" data-tauri-drag-region>
      <span className="titlebar__title" data-tauri-drag-region>
        {title}
      </span>
      <div className="titlebar__middle" data-tauri-drag-region>
        {children}
      </div>
      <div className="titlebar__controls">
        <button type="button" aria-label="Minimize" onClick={() => void appWindow.minimize()}>
          <Minus size={16} aria-hidden="true" />
        </button>
        <button type="button" aria-label="Maximize" onClick={() => void appWindow.toggleMaximize()}>
          <Square size={13} aria-hidden="true" />
        </button>
        <button
          type="button"
          aria-label="Close"
          className="titlebar__close"
          onClick={() => void appWindow.close()}
        >
          <X size={16} aria-hidden="true" />
        </button>
      </div>
    </header>
  );
}
