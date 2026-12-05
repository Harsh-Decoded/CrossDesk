import { LoaderCircle, Unplug } from "lucide-react";
import { useEffect, useState } from "react";

import { currentWindow } from "../../api/appWindow";
import { TitleBar } from "../../components/TitleBar";
import { Toast } from "../../components/Toast";
import { RemoteSession } from "./RemoteSession";
import { useViewerSession, type ViewerState } from "./useViewerSession";

/** The whole page of a session window: connecting, the remote screen, then the end. */
export function SessionWindow() {
  const viewer = useViewerSession();
  const [toast, setToast] = useState<string | null>(null);
  const { state } = viewer;

  useEffect(() => {
    const name = state.phase === "live" ? state.info.host.name : null;
    if (name) void currentWindow().setTitle(`${name} - CrossDesk`);
  }, [state]);

  return (
    <div className="session-window">
      {state.phase === "live" ? (
        <RemoteSession
          info={state.info}
          permissions={state.permissions}
          transfers={viewer.transfers}
          attachFrames={viewer.attachFrames}
          onDisconnect={viewer.disconnect}
          onMessage={setToast}
        />
      ) : (
        <>
          <TitleBar title="CrossDesk" />
          <StatusCard state={state} />
        </>
      )}
      <Toast message={toast} onDone={() => setToast(null)} />
    </div>
  );
}

function StatusCard({ state }: { state: Exclude<ViewerState, { phase: "live" }> }) {
  const close = () => void currentWindow().close();
  return (
    <main className="status-card-wrap">
      <section className="panel status-card" aria-live="polite">
        {state.phase === "connecting" && (
          <>
            <LoaderCircle className="spin" size={32} aria-hidden="true" />
            <h1 className="dialog__title">Connecting to {state.target || "the device"}</h1>
            <p className="field__hint">Checking the device's identity and signing in.</p>
          </>
        )}
        {state.phase === "awaiting" && (
          <>
            <h1 className="dialog__title">Waiting for the other person to accept</h1>
            <div className="code-match">
              <span className="field__hint">They should see the same code on their screen:</span>
              <span className="code-match__value">{state.code}</span>
            </div>
          </>
        )}
        {state.phase === "ended" && (
          <>
            <Unplug size={32} aria-hidden="true" />
            <h1 className="dialog__title">Session ended</h1>
            <p>{state.reason}</p>
          </>
        )}
        <button type="button" className="button" onClick={close}>
          {state.phase === "ended" ? "Close window" : "Cancel"}
        </button>
      </section>
    </main>
  );
}
