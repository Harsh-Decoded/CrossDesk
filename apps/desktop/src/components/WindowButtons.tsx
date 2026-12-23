import { currentWindow } from "../api/appWindow";

function WindowButton({
  name,
  path,
  onClick,
}: {
  name: string;
  path: string;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      className="window-button"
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
 * Minimise, maximise and close. The app draws its own title bar; if a page stops responding, the
 * app brings back the one of the system.
 */
export function WindowButtons() {
  const appWindow = currentWindow();
  return (
    <div className="window-buttons">
      <WindowButton name="Minimise" path="M1 6.5h10" onClick={() => void appWindow.minimize()} />
      <WindowButton
        name="Maximise"
        path="M1.5 1.5h9v9h-9z"
        onClick={() => void appWindow.toggleMaximize()}
      />
      <WindowButton
        name="Close"
        path="M1 1l10 10M11 1L1 11"
        onClick={() => void appWindow.close()}
      />
    </div>
  );
}
