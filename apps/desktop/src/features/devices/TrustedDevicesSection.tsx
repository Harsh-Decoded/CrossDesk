import { useCallback, useEffect, useState } from "react";

import { useBackend } from "../../api";
import type { TrustedDevice } from "../../api/types";
import { DeviceRow } from "../../components/DeviceRow";
import { errorMessage, timeAgo } from "../../lib/format";
import { permissionSummary } from "../../lib/labels";

function describe(device: TrustedDevice): string {
  const seen = device.lastSeenUnix ? timeAgo(device.lastSeenUnix) : "never connected";
  return `${permissionSummary(device.permissions).join(", ")}; ${seen}`;
}

/** Devices that may connect to this computer without anyone approving. */
export function TrustedDevicesSection({ onMessage }: { onMessage: (message: string) => void }) {
  const backend = useBackend();
  const [devices, setDevices] = useState<TrustedDevice[] | null>(null);

  const load = useCallback(() => void backend.trustedDevices().then(setDevices), [backend]);
  useEffect(load, [load]);

  const revoke = async (device: TrustedDevice) => {
    const sure = window.confirm(
      `Remove access for ${device.name}? It will be disconnected now and must ask again next time.`,
    );
    if (!sure) return;
    try {
      await backend.revokeDevice(device.fingerprint);
      onMessage(`${device.name} can no longer connect without asking.`);
      load();
    } catch (error) {
      onMessage(errorMessage(error));
    }
  };

  return (
    <section className="panel" aria-labelledby="trusted-title">
      <h2 id="trusted-title" className="panel__title">
        Trusted by this computer
      </h2>
      <p className="field__hint">
        These devices connect without anyone approving. A device is added when you tick "connect
        later without asking" while allowing it.
      </p>
      {devices === null ? null : devices.length === 0 ? (
        <p className="empty">
          No trusted devices. Every connection needs your approval or the password.
        </p>
      ) : (
        <ul className="device-list">
          {devices.map((device) => (
            <DeviceRow
              key={device.fingerprint}
              name={device.name}
              platform={device.platform}
              deviceId={device.deviceId}
              detail={describe(device)}
            >
              <button
                type="button"
                className="button button--danger"
                onClick={() => void revoke(device)}
              >
                Remove access
              </button>
            </DeviceRow>
          ))}
        </ul>
      )}
    </section>
  );
}
