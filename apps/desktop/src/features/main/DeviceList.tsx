import type { Dispatch, SetStateAction } from "react";

import { useBackend } from "../../api";
import type { Device, Overview, Person, Platform } from "../../api/types";
import { Button } from "../../components/Button";
import { DevicePicture, type Lamp } from "../../components/DevicePicture";
import { Icon } from "../../components/Icon";
import { Problem } from "../../components/Rows";
import { useStart } from "../../look";
import { ConnectField } from "./ConnectField";
import { listedDevices, type Place, type Shown } from "./place";
import { NO_SEARCH, type Search } from "./search";
import { useAction } from "../../lib/useAction";

const PICTURE_SIZE = 28;
const FIRST_START =
  "Computers you connect to stay here. Others on your network show up by themselves.";

interface PeopleProps {
  overview: Overview;
  shown: Shown;
  onOpen: (place: Place) => void;
}

interface DeviceListProps extends PeopleProps {
  search: Search;
  onSearch: Dispatch<SetStateAction<Search>>;
}

/** The frame on the left: everyone who is connected, this computer, and the other devices. */
export function DeviceList({ overview, shown, onOpen, search, onSearch }: DeviceListProps) {
  const backend = useBackend();
  const { look, words } = useStart();
  const { problem, run } = useAction();
  const { typed, sameName } = search;

  const type = (text: string) => {
    onSearch({ typed: text, sameName: [] });
    if (problem) void run(async () => undefined);
  };
  const connect = (target: string) =>
    void run(async () => {
      const opening = await backend.openSession(target);
      if (opening.kind === "several") {
        onSearch((now) => ({ ...now, sameName: opening.value }));
      } else {
        onSearch(NO_SEARCH);
      }
    });

  const text = typed.trim().toLowerCase();
  const matches = (device: Device) =>
    sameName.length > 0 ? sameName.includes(device.id) : device.search.includes(text);
  const devices = look.canConnect ? listedDevices(overview) : [];
  const found = devices.filter(matches);
  const near = found.filter((device) => device.near);
  const saved = found.filter((device) => !device.near);
  const isFresh = look.canConnect && !devices.some((device) => device.saved);

  const showsSelf = ["self", "trusted", "activity"].includes(shown.page);
  // A click leaves the list as it is: the second click of a double click must hit the same row.
  const row = (device: Device) => (
    <DeviceRow
      key={device.id}
      name={device.name}
      about={device.system}
      platform={device.platform}
      lamp={device.near ? "lit" : "dark"}
      when={device.when}
      isOpen={shown.page === "device" && shown.device.id === device.id}
      onOpen={() => onOpen({ page: "device", id: device.id })}
      onConnect={() => connect(device.id)}
    />
  );

  return (
    <nav className="device-list" aria-label="Devices">
      {look.canConnect && (
        <ConnectField text={typed} onType={type} onConnect={() => connect(typed.trim())} />
      )}
      <div className="device-list__groups">
        <Problem text={problem} />
        <ConnectedNow overview={overview} shown={shown} onOpen={onOpen} />
        {!text && look.canBeSeen && (
          <ul>
            <DeviceRow
              name={overview.here.name}
              about="This computer"
              platform={overview.here.platform}
              lamp="lit"
              isOpen={showsSelf}
              onOpen={() => onOpen({ page: "self" })}
            />
          </ul>
        )}
        {sameName.length > 0 && <p className="device-list__note">{words.severalFound}</p>}
        {near.length > 0 && (
          <DeviceGroup title="On your network">{near.map((device) => row(device))}</DeviceGroup>
        )}
        {saved.length > 0 && (
          <DeviceGroup title="Saved">{saved.map((device) => row(device))}</DeviceGroup>
        )}
        {text && found.length === 0 && <p className="device-list__note">{words.nothingFound}</p>}
        {!text && isFresh && (
          <p className="device-list__note device-list__note--first">{FIRST_START}</p>
        )}
      </div>
      <div>
        {overview.update.kind === "ready" && (
          <button type="button" className="foot-row" onClick={() => onOpen({ page: "settings" })}>
            <Icon name="update" /> Update ready
          </button>
        )}
        {look.help && (
          <p className="foot-row">
            <Icon name="help" />
            <span>{look.help}</span>
          </p>
        )}
        <button
          type="button"
          className="foot-row"
          aria-current={shown.page === "settings"}
          onClick={() => onOpen({ page: "settings" })}
        >
          <Icon name="sliders" /> Settings
        </button>
      </div>
    </nav>
  );
}

function DeviceGroup({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div>
      <h2 className="caption">{title}</h2>
      <ul>{children}</ul>
    </div>
  );
}

interface DeviceRowProps {
  name: string;
  about: string;
  platform: Platform;
  lamp: Lamp;
  when?: string;
  isOpen: boolean;
  onOpen: () => void;
  onConnect?: () => void;
}

function DeviceRow(props: DeviceRowProps) {
  const { name, about, platform, lamp, when, isOpen, onOpen, onConnect } = props;
  return (
    <li>
      <button
        type="button"
        className="device-row"
        title={name}
        aria-current={isOpen}
        onClick={onOpen}
        onDoubleClick={onConnect}
      >
        <DevicePicture platform={platform} lamp={lamp} size={PICTURE_SIZE} onFrame />
        <span className="device-row__text">
          <span className="one-line">{name}</span>
          <span className="device-row__about">{about}</span>
        </span>
        {when && <span className="device-row__when">{when}</span>}
      </button>
    </li>
  );
}

/** Who is connected is always visible, and ending it is one step away. */
function ConnectedNow({ overview, shown, onOpen }: PeopleProps) {
  const backend = useBackend();
  const { persons } = overview.people;
  const isOpen = (person: Person) =>
    shown.page === "person" && shown.person.sessionId === person.sessionId;

  // The empty element stays, so that a screen reader tells when someone connects.
  return (
    <div role="status" className="connected-now">
      {persons.length > 0 && (
        <>
          <div className="connected-now__head">
            <h2 className="caption">Connected now</h2>
            {persons.length > 1 && (
              <button
                type="button"
                className="connected-now__end-all"
                onClick={() => void backend.endEveryone().catch(() => undefined)}
              >
                End all
              </button>
            )}
          </div>
          <ul>
            {persons.map((person) => (
              <li key={person.sessionId} className="person-row" data-open={isOpen(person)}>
                <button
                  type="button"
                  className="device-row"
                  title={person.name}
                  aria-current={isOpen(person)}
                  onClick={() =>
                    onOpen({ page: "device", id: person.deviceId, sessionId: person.sessionId })
                  }
                >
                  <DevicePicture
                    platform={person.platform}
                    lamp="live"
                    size={PICTURE_SIZE}
                    onFrame
                  />
                  <span className="device-row__text">
                    <span className="one-line">{person.name}</span>
                    <span className="device-row__about">{person.summary}</span>
                  </span>
                </button>
                <Button
                  kind="frame"
                  aria-label={person.endLabel}
                  onClick={() => void backend.endPerson(person.sessionId).catch(() => undefined)}
                >
                  End
                </Button>
              </li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}
