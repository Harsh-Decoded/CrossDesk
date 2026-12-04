import { useCallback, useEffect, useState } from "react";

import { useBackend } from "../../api";
import type { TrustedDevice } from "../../api/types";
import { permissionSummary } from "../../lib/labels";
import { errorMessage, platformName, timeAgo } from "../../lib/format";

export function TrustedDevicesPage({ onMessage }: { onMessage: (message: string) => void }) {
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
    <div className="page">
      <h1 className="page-title">Trusted devices</h1>
      <p className="page-intro">
        These devices can connect to this computer without anyone approving. You added each one by
        ticking "connect later without asking" when it first asked to join.
      </p>
      {devices === null ? null : devices.length === 0 ? (
        <p className="empty">
          No trusted devices. Every connection needs your approval or the password.
        </p>
      ) : (
        <table className="table">
          <thead>
            <tr>
              <th scope="col">Device</th>
              <th scope="col">Allowed to</th>
              <th scope="col">Last connected</th>
              <th scope="col">
                <span className="visually-hidden">Actions</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {devices.map((device) => (
              <tr key={device.fingerprint}>
                <td>
                  <strong>{device.name}</strong>
                  <br />
                  <span className="field__hint">
                    {platformName(device.platform)}, ID{" "}
                    <span className="nowrap">{device.deviceId}</span>
                  </span>
                </td>
                <td>
                  <span className="pills">
                    {permissionSummary(device.permissions).map((label) => (
                      <span key={label} className="pill">
                        {label}
                      </span>
                    ))}
                  </span>
                </td>
                <td className="numeric">
                  {device.lastSeenUnix ? timeAgo(device.lastSeenUnix) : "Never"}
                </td>
                <td>
                  <button
                    type="button"
                    className="button button--danger"
                    onClick={() => void revoke(device)}
                  >
                    Remove access
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
