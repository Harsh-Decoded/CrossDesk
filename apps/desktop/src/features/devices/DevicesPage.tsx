import type { ConnectRequest } from "../../api/types";
import { DeviceRow } from "../../components/DeviceRow";
import { connectRequest } from "../../lib/connect";
import { timeAgo } from "../../lib/format";
import { TrustedDevicesSection } from "./TrustedDevicesSection";
import { useDeviceLists } from "./useDeviceLists";

interface Props {
  onConnect: (request: ConnectRequest) => void;
  onMessage: (message: string) => void;
}

/** Devices on the network, devices connected to before, and devices this one trusts. */
export function DevicesPage({ onConnect, onMessage }: Props) {
  const { nearby, saved, forget } = useDeviceLists();

  return (
    <div className="page page--stack">
      <h1 className="page-title">Devices</h1>

      <section className="panel" aria-labelledby="nearby-title">
        <h2 id="nearby-title" className="panel__title">
          On your network
        </h2>
        {nearby.length === 0 ? (
          <p className="empty">No other CrossDesk devices found on this network yet.</p>
        ) : (
          <ul className="device-list">
            {nearby.map((device) => (
              <DeviceRow
                key={device.instance}
                name={device.name}
                platform={device.platform}
                deviceId={device.deviceId}
              >
                <button
                  type="button"
                  className="button"
                  aria-label={`Connect to ${device.name}`}
                  onClick={() =>
                    onConnect(connectRequest(device.deviceId ?? device.addresses[0] ?? ""))
                  }
                >
                  Connect
                </button>
              </DeviceRow>
            ))}
          </ul>
        )}
      </section>

      <section className="panel" aria-labelledby="remembered-title">
        <h2 id="remembered-title" className="panel__title">
          Remembered
        </h2>
        <p className="field__hint">
          Devices this computer connected to. CrossDesk warns you if one of them changes identity.
        </p>
        {saved.length === 0 ? (
          <p className="empty">Devices you connect to appear here.</p>
        ) : (
          <ul className="device-list">
            {saved.map((host) => (
              <DeviceRow
                key={host.fingerprint}
                name={host.name}
                platform={host.platform}
                deviceId={host.deviceId}
                detail={`${host.address}, ${timeAgo(host.lastConnectedUnix)}`}
              >
                <button
                  type="button"
                  className="button"
                  aria-label={`Connect to ${host.name}`}
                  onClick={() => onConnect(connectRequest(host.address))}
                >
                  Connect
                </button>
                <button
                  type="button"
                  className="button button--quiet"
                  aria-label={`Forget ${host.name}`}
                  onClick={() => void forget(host.fingerprint)}
                >
                  Forget
                </button>
              </DeviceRow>
            ))}
          </ul>
        )}
      </section>

      <TrustedDevicesSection onMessage={onMessage} />
    </div>
  );
}
