import type { ConnectRequest, SavedHost } from "../../api/types";
import { DeviceRow } from "../../components/DeviceRow";
import { connectRequest } from "../../lib/connect";
import { timeAgo } from "../../lib/format";

const SHOWN = 5;

interface Props {
  saved: SavedHost[];
  onConnect: (request: ConnectRequest) => void;
}

/** The last few devices this computer connected to, one click away. */
export function RecentPanel({ saved, onConnect }: Props) {
  return (
    <section className="panel" aria-labelledby="recent-title">
      <h2 id="recent-title" className="panel__title">
        Recent
      </h2>
      {saved.length === 0 ? (
        <p className="empty">Devices you connect to appear here.</p>
      ) : (
        <ul className="device-list">
          {saved.slice(0, SHOWN).map((host) => (
            <DeviceRow
              key={host.fingerprint}
              name={host.name}
              platform={host.platform}
              deviceId={host.deviceId}
              detail={timeAgo(host.lastConnectedUnix)}
            >
              <button
                type="button"
                className="button"
                aria-label={`Connect to ${host.name}`}
                onClick={() => onConnect(connectRequest(host.address))}
              >
                Connect
              </button>
            </DeviceRow>
          ))}
        </ul>
      )}
    </section>
  );
}
