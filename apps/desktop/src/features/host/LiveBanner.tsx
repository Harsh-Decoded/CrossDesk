import { useBackend } from "../../api";
import type { HostSession } from "../../api/types";

function headline(sessions: HostSession[]): string {
  const [first] = sessions;
  if (!first) return "";
  if (sessions.length > 1) return `${sessions.length} people are connected to this computer`;
  const verb = first.permissions.controlInput ? "controlling" : "viewing";
  return `${first.viewer.name} is ${verb} this computer`;
}

/** Always-visible amber strip while anyone is connected. Required: sessions are never hidden. */
export function LiveBanner({ sessions }: { sessions: HostSession[] }) {
  const backend = useBackend();
  if (sessions.length === 0) return null;

  return (
    <section className="live-banner" aria-live="assertive" aria-label="Active remote session">
      <span className="live-banner__light" aria-hidden="true" />
      <p className="live-banner__text">
        {headline(sessions)}
        <small>They see everything on your screen until you end the session.</small>
      </p>
      <button
        type="button"
        className="button button--on-live"
        onClick={() => void backend.endAllHostSessions()}
      >
        {sessions.length > 1 ? "End all sessions" : "End session"}
      </button>
    </section>
  );
}
