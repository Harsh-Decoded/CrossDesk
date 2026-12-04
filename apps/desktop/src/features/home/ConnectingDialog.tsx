import { Dialog } from "../../components/Dialog";
import type { ViewerState } from "../session/useViewerSession";

interface Props {
  state: ViewerState;
  onCancel: () => void;
}

/** Shown while connecting, and while the person at the other computer decides. */
export function ConnectingDialog({ state, onCancel }: Props) {
  const open = state.phase === "connecting" || state.phase === "awaiting";
  return (
    <Dialog open={open} labelledBy="connecting-title" onCancel={onCancel}>
      {state.phase === "connecting" && (
        <div className="dialog__body">
          <h2 id="connecting-title" className="dialog__title">
            Connecting to {state.address}
          </h2>
          <p className="field__hint">Checking the device's identity and signing in.</p>
        </div>
      )}
      {state.phase === "awaiting" && (
        <div className="dialog__body">
          <h2 id="connecting-title" className="dialog__title">
            Waiting for the other person to accept
          </h2>
          <div className="code-match">
            <span className="field__hint">They should see the same code on their screen:</span>
            <span className="code-match__value">{state.code}</span>
          </div>
        </div>
      )}
      <div className="dialog__actions">
        <button type="button" className="button" onClick={onCancel}>
          Cancel
        </button>
      </div>
    </Dialog>
  );
}
