import {
  Activity,
  House,
  Settings as SettingsIcon,
  ShieldCheck,
  type LucideIcon,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";

import { useBackend } from "./api";
import type { ConnectRequest, Overview } from "./api/types";
import { TitleBar } from "./components/TitleBar";
import { Toast } from "./components/Toast";
import { ActivityPage } from "./features/activity/ActivityPage";
import { ConnectPanel } from "./features/home/ConnectPanel";
import { ThisDevicePanel } from "./features/home/ThisDevicePanel";
import { ConsentDialog } from "./features/host/ConsentDialog";
import { HostSessionsList } from "./features/host/HostSessionsList";
import { LiveBanner } from "./features/host/LiveBanner";
import { useHostSessions } from "./features/host/useHostSessions";
import { SettingsPage } from "./features/settings/SettingsPage";
import { TrustedDevicesPage } from "./features/trusted/TrustedDevicesPage";
import { errorMessage } from "./lib/format";

type Page = "home" | "trusted" | "activity" | "settings";

const PAGES: { id: Page; label: string; icon: LucideIcon }[] = [
  { id: "home", label: "Home", icon: House },
  { id: "trusted", label: "Trusted devices", icon: ShieldCheck },
  { id: "activity", label: "Activity", icon: Activity },
  { id: "settings", label: "Settings", icon: SettingsIcon },
];

/** The main window: this computer, connecting to others, and the settings. */
export function App() {
  const backend = useBackend();
  const [page, setPage] = useState<Page>("home");
  const [overview, setOverview] = useState<Overview | null>(null);
  const [localToast, setToast] = useState<string | null>(null);
  const host = useHostSessions();

  const refreshOverview = useCallback(
    () => void backend.getOverview().then(setOverview),
    [backend],
  );
  useEffect(refreshOverview, [refreshOverview]);
  const toast = localToast ?? host.notice;

  const { clearNotice } = host;
  const clearToast = useCallback(() => {
    setToast(null);
    clearNotice();
  }, [clearNotice]);

  const openSession = (request: ConnectRequest) =>
    void backend.openSession(request).catch((error: unknown) => setToast(errorMessage(error)));

  return (
    <div className="shell">
      <TitleBar title={<span className="wordmark">CrossDesk</span>} />
      <LiveBanner sessions={host.sessions} />
      <div className="shell__body">
        <nav className="sidebar" aria-label="Main">
          {PAGES.map(({ id, label, icon: Icon }) => (
            <button
              key={id}
              type="button"
              title={label}
              aria-current={page === id ? "page" : undefined}
              onClick={() => {
                setPage(id);
                if (id === "home") refreshOverview();
              }}
            >
              <Icon size={18} aria-hidden="true" />
              <span className="sidebar__label">{label}</span>
            </button>
          ))}
        </nav>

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
                  <ConnectPanel onConnect={openSession} />
                </div>
              )}
            </div>
          )}
          {page === "trusted" && <TrustedDevicesPage onMessage={setToast} />}
          {page === "activity" && <ActivityPage />}
          {page === "settings" && <SettingsPage onMessage={setToast} />}
        </main>
      </div>

      <ConsentDialog />
      <Toast message={toast} onDone={clearToast} />
    </div>
  );
}
