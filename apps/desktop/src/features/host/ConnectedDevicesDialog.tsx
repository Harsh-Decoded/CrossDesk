import { useBackend } from "../../api";
import type { HostSession, Permissions } from "../../api/types";
import { Dialog } from "../../components/Dialog";
import { Switch } from "../../components/Switch";
import { errorMessage } from "../../lib/format";

const METHOD_LABELS: Record<HostSession["method"], string> = {
  attended: "you allowed it",
  password: "signed in with the password",
  trustedDevice: "trusted device",
};

interface Props {
  open: boolean;
  sessions: HostSession[];
  onClose: () => void;
  onMessage: (message: string) => void;
}

/** Everyone connected to this computer, with what each may do. */
export function ConnectedDevicesDialog({ open, sessions, onClose, onMessage }: Props) {
  const backend = useBackend();

  const change = (session: HostSession, permissions: Partial<Permissions>) =>
    void backend
      .setHostSessionPermissions(session.sessionId, { ...session.permissions, ...permissions })
      .catch((error: unknown) => onMessage(errorMessage(error)));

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
    <Dialog open={open && sessions.length > 0} labelledBy="connected-title" onCancel={onClose}>
      <div className="dialog__body">
        <h2 id="connected-title" className="dialog__title">
          Connected devices
        </h2>
        <ul className="connected-list">
          {sessions.map((session) => (
            <li key={session.sessionId} className="connected">
              <p className="connected__who">
                <strong>{session.viewer.name}</strong>
                <small>
                  {session.viewer.deviceId}, {METHOD_LABELS[session.method]}
                </small>
              </p>
              <Switch
                label="Control this computer"
                checked={session.permissions.controlInput}
                onChange={(controlInput) => change(session, { controlInput })}
              />
              <Switch
                label="Share the clipboard"
                checked={session.permissions.clipboard}
                onChange={(clipboard) => change(session, { clipboard })}
              />
              <div className="inline-actions">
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
                  End session
                </button>
              </div>
            </li>
          ))}
        </ul>
      </div>
      <div className="dialog__actions">
        <button type="button" className="button" onClick={onClose}>
          Close
        </button>
      </div>
    </Dialog>
  );
}
