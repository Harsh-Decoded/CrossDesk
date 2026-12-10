import {
  Activity,
  House,
  MonitorSmartphone,
  Settings as SettingsIcon,
  type LucideIcon,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";

import { useBackend } from "./api";
import type { ConnectRequest, Overview } from "./api/types";
import { TitleBar } from "./components/TitleBar";
import { Toast } from "./components/Toast";
import { ActivityPage } from "./features/activity/ActivityPage";
import { DevicesPage } from "./features/devices/DevicesPage";
import { useDeviceLists } from "./features/devices/useDeviceLists";
import { ConnectPanel } from "./features/home/ConnectPanel";
import { RecentPanel } from "./features/home/RecentPanel";
import { ThisDevicePanel } from "./features/home/ThisDevicePanel";
import { ConnectedDevicesDialog } from "./features/host/ConnectedDevicesDialog";
import { ConsentDialog } from "./features/host/ConsentDialog";
import { LiveBanner } from "./features/host/LiveBanner";
import { useHostSessions } from "./features/host/useHostSessions";
import { SettingsPage } from "./features/settings/SettingsPage";
import { errorMessage } from "./lib/format";

type Page = "home" | "devices" | "activity" | "settings";

/** Same four places, with the same names, on every platform. */
const PAGES: { id: Page; label: string; icon: LucideIcon }[] = [
  { id: "home", label: "Home", icon: House },
  { id: "devices", label: "Devices", icon: MonitorSmartphone },
  { id: "activity", label: "Activity", icon: Activity },
  { id: "settings", label: "Settings", icon: SettingsIcon },
];

/** The main window: this computer, connecting to others, and the settings. */
export function App() {
  const backend = useBackend();
  const [page, setPage] = useState<Page>("home");
  const [overview, setOverview] = useState<Overview | null>(null);
  const [localToast, setToast] = useState<string | null>(null);
  const [manageOpen, setManageOpen] = useState(false);
  const host = useHostSessions();
  // Close the list when everyone has left, or it would pop up again when the next person connects.
  if (manageOpen && host.sessions.length === 0) setManageOpen(false);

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
      <LiveBanner sessions={host.sessions} onManage={() => setManageOpen(true)} />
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
          {page === "home" && overview && (
            <HomePage
              overview={overview}
              onChanged={refreshOverview}
              onConnect={openSession}
              onMessage={setToast}
            />
          )}
          {page === "devices" && <DevicesPage onConnect={openSession} onMessage={setToast} />}
          {page === "activity" && <ActivityPage />}
          {page === "settings" && <SettingsPage />}
        </main>
      </div>

      <ConnectedDevicesDialog
        open={manageOpen}
        sessions={host.sessions}
        onClose={() => setManageOpen(false)}
        onMessage={setToast}
      />
      <ConsentDialog />
      <Toast message={toast} onDone={clearToast} />
    </div>
  );
}

interface HomeProps {
  overview: Overview;
  onChanged: () => void;
  onConnect: (request: ConnectRequest) => void;
  onMessage: (message: string) => void;
}

function HomePage({ overview, onChanged, onConnect, onMessage }: HomeProps) {
  const { saved } = useDeviceLists();
  return (
    <div className="page home">
      <ThisDevicePanel overview={overview} onChanged={onChanged} onMessage={onMessage} />
      <div className="home__side">
        <ConnectPanel onConnect={onConnect} />
        <RecentPanel saved={saved} onConnect={onConnect} />
      </div>
    </div>
  );
}
