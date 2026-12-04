import { useCallback, useEffect, useState } from "react";

import { useBackend } from "./api";
import type { Overview } from "./api/types";
import { Toast } from "./components/Toast";
import { ActivityPage } from "./features/activity/ActivityPage";
import { ConnectPanel } from "./features/home/ConnectPanel";
import { ConnectingDialog } from "./features/home/ConnectingDialog";
import { ThisDevicePanel } from "./features/home/ThisDevicePanel";
import { ConsentDialog } from "./features/host/ConsentDialog";
import { HostSessionsList } from "./features/host/HostSessionsList";
import { LiveBanner } from "./features/host/LiveBanner";
import { useHostSessions } from "./features/host/useHostSessions";
import { RemoteSession } from "./features/session/RemoteSession";
import { useViewerSession } from "./features/session/useViewerSession";
import { SettingsPage } from "./features/settings/SettingsPage";
import { TrustedDevicesPage } from "./features/trusted/TrustedDevicesPage";

type Page = "home" | "trusted" | "activity" | "settings";

const PAGES: { id: Page; label: string }[] = [
  { id: "home", label: "Home" },
  { id: "trusted", label: "Trusted devices" },
  { id: "activity", label: "Activity" },
  { id: "settings", label: "Settings" },
];

export function App() {
  const backend = useBackend();
  const [page, setPage] = useState<Page>("home");
  const [overview, setOverview] = useState<Overview | null>(null);
  const [localToast, setToast] = useState<string | null>(null);
  const host = useHostSessions();
  const viewer = useViewerSession();

  const refreshOverview = useCallback(
    () => void backend.getOverview().then(setOverview),
    [backend],
  );
  useEffect(refreshOverview, [refreshOverview]);
  const toast = localToast ?? host.notice ?? viewer.message;

  const { clearNotice } = host;
  const { setMessage } = viewer;
  const clearToast = useCallback(() => {
    setToast(null);
    clearNotice();
    setMessage(null);
  }, [clearNotice, setMessage]);

  return (
    <div className="shell">
      <header className="topbar">
        <span className="wordmark">CrossDesk</span>
        <nav className="nav" aria-label="Main">
          {PAGES.map(({ id, label }) => (
            <button
              key={id}
              type="button"
              aria-current={page === id ? "page" : undefined}
              onClick={() => {
                setPage(id);
                if (id === "home") refreshOverview();
              }}
            >
              {label}
            </button>
          ))}
        </nav>
      </header>

      <LiveBanner sessions={host.sessions} />

      <main className="content">
        {page === "home" && (
          <div className="page">
            <HostSessionsList sessions={host.sessions} onMessage={setToast} />
            {overview && (
              <div className="home">
                <ThisDevicePanel
                  overview={overview}
                  onChanged={refreshOverview}
                  onMessage={setToast}
                />
                <ConnectPanel
                  busy={viewer.state.phase !== "idle"}
                  onConnect={(r) => void viewer.connect(r)}
                />
              </div>
            )}
          </div>
        )}
        {page === "trusted" && <TrustedDevicesPage onMessage={setToast} />}
        {page === "activity" && <ActivityPage />}
        {page === "settings" && <SettingsPage onMessage={setToast} />}
      </main>

      {viewer.state.phase === "live" && (
        <RemoteSession
          info={viewer.state.info}
          permissions={viewer.state.permissions}
          transfers={viewer.transfers}
          attachFrames={viewer.attachFrames}
          onDisconnect={viewer.disconnect}
          onMessage={setToast}
        />
      )}
      <ConnectingDialog state={viewer.state} onCancel={viewer.disconnect} />
      <ConsentDialog />
      <Toast message={toast} onDone={clearToast} />
    </div>
  );
}
