import { useState } from "react";

import type { Overview } from "../../api/types";
import { Company } from "../../components/Company";
import { WindowButtons } from "../../components/WindowButtons";
import { useTitleFocus } from "../../lib/useTitleFocus";
import { useStart } from "../../look";
import { ActivityPage } from "./ActivityPage";
import { AskDialog } from "./AskDialog";
import { DeviceList } from "./DeviceList";
import { DevicePage } from "./DevicePage";
import { PersonPage } from "./PersonPage";
import { pageKey, shownPage, type Place, type Shown } from "./place";
import { NO_SEARCH } from "./search";
import { SettingsPage } from "./SettingsPage";
import { ThisComputerPage } from "./ThisComputerPage";
import { TrustedPage } from "./TrustedPage";
import { useOverview } from "./useOverview";

/** The company and the devices in the frame, one page beside them, and the question on top. */
export function MainWindow() {
  const { look } = useStart();
  const { overview, renew } = useOverview();
  const [place, setPlace] = useState<Place>({ page: "self" });
  const [search, setSearch] = useState(NO_SEARCH);
  const shown = overview && shownPage(place, overview, look);
  useTitleFocus();

  return (
    <div className="window">
      <header className="title-bar" data-tauri-drag-region>
        <div className="title-bar__company" data-tauri-drag-region>
          <Company />
        </div>
        <WindowButtons />
      </header>
      {overview && shown && (
        <>
          <div className="window__body">
            <DeviceList
              overview={overview}
              shown={shown}
              onOpen={setPlace}
              search={search}
              onSearch={setSearch}
            />
            {/* A new element for each page, so that it starts at the top. */}
            <main key={pageKey(shown)} className="page">
              <div className="page__content">
                <Page
                  overview={overview}
                  shown={shown}
                  onOpen={setPlace}
                  onConnected={() => setSearch(NO_SEARCH)}
                  renew={renew}
                />
              </div>
            </main>
          </div>
          {overview.ask && <AskDialog key={overview.ask.id} ask={overview.ask} />}
        </>
      )}
    </div>
  );
}

export interface PageProps {
  overview: Overview;
  onOpen: (place: Place) => void;
  /** Asks the core again, and waits for the answer. */
  renew: () => Promise<void>;
}

interface ShownPageProps extends PageProps {
  shown: Shown;
  /** A connection to another device was opened. */
  onConnected: () => void;
}

function Page({ shown, onConnected, ...props }: ShownPageProps) {
  const { overview, onOpen } = props;
  switch (shown.page) {
    case "self":
      return <ThisComputerPage {...props} />;
    case "device":
      return (
        <DevicePage
          device={shown.device}
          visits={overview.activity.rows.filter(
            (row) => row.kind === "visit" && row.deviceId === shown.device.id,
          )}
          onConnected={onConnected}
          onForgotten={() => onOpen({ page: "self" })}
        />
      );
    case "person":
      return (
        <PersonPage
          person={shown.person}
          files={overview.files.filter((file) => file.sessionId === shown.person.sessionId)}
        />
      );
    case "trusted":
      return <TrustedPage {...props} />;
    case "activity":
      return <ActivityPage {...props} />;
    case "settings":
      return <SettingsPage {...props} />;
  }
}
