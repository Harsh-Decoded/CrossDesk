import { useBackend } from "../../api";
import type { HostSession } from "../../api/types";
import { errorMessage } from "../../lib/format";

const METHOD_LABELS: Record<HostSession["method"], string> = {
  attended: "you allowed it",
  password: "signed in with the password",
  trustedDevice: "trusted device",
};

interface Props {
  sessions: HostSession[];
  onMessage: (message: string) => void;
}

/** Who is connected right now, with controls to limit or end each session. */
export function HostSessionsList({ sessions, onMessage }: Props) {
  const backend = useBackend();
  if (sessions.length === 0) return null;

  const sendFile = async (sessionId: string) => {
    const path = await backend.pickFile();
    if (!path) return;
    try {
      await backend.sendFileToViewer(sessionId, path);
      onMessage("File sent.");
    } catch (error) {
      onMessage(errorMessage(error));
    }
  };

  return (
    <section className="host-sessions" aria-label="People connected to this computer">
      {sessions.map((session) => (
        <article key={session.sessionId} className="host-session">
          <div className="host-session__who">
            <strong>{session.viewer.name}</strong>
            <small>
              {session.viewer.deviceId}, {METHOD_LABELS[session.method]}
            </small>
          </div>
          <label className="switch">
            <input
              type="checkbox"
              role="switch"
              checked={session.permissions.controlInput}
              onChange={(event) =>
                void backend.setHostSessionPermissions(session.sessionId, {
                  ...session.permissions,
                  controlInput: event.target.checked,
                })
              }
            />
            <span className="switch__text">Allow control</span>
          </label>
          {session.permissions.fileTransfer && (
            <button
              type="button"
              className="button"
              onClick={() => void sendFile(session.sessionId)}
            >
              Send a file
            </button>
          )}
          <button
            type="button"
            className="button button--danger"
            onClick={() => void backend.endHostSession(session.sessionId)}
          >
            End
          </button>
        </article>
      ))}
    </section>
  );
}
