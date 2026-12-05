import { useEffect, useState, type FormEvent } from "react";

import { useBackend } from "../../api";
import type { AuthMethod, ConnectRequest, NearbyDevice, SavedHost } from "../../api/types";
import { platformName, timeAgo } from "../../lib/format";

const METHODS: { value: AuthMethod; label: string }[] = [
  { value: "attended", label: "Ask to join" },
  { value: "password", label: "Password" },
  { value: "trustedDevice", label: "Trusted device" },
];

interface Props {
  onConnect: (request: ConnectRequest) => void;
}

/** Connect to another device by device ID or address. Each session opens its own window. */
export function ConnectPanel({ onConnect }: Props) {
  const backend = useBackend();
  const [address, setAddress] = useState("");
  const [method, setMethod] = useState<AuthMethod>("attended");
  const [password, setPassword] = useState("");
  const [remember, setRemember] = useState(true);
  const [nearby, setNearby] = useState<NearbyDevice[]>([]);
  const [saved, setSaved] = useState<SavedHost[]>([]);

  useEffect(() => {
    void backend.listNearby().then(setNearby);
    void backend.listSavedHosts().then(setSaved);
    const subscription = backend.onNearbyChanged(setNearby);
    return () => void subscription.then((unsubscribe) => unsubscribe());
  }, [backend]);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    const request: ConnectRequest = { address: address.trim(), method, remember };
    onConnect(method === "password" ? { ...request, password } : request);
  };

  const forget = async (fingerprint: string) => {
    await backend.forgetSavedHost(fingerprint);
    setSaved(await backend.listSavedHosts());
  };

  return (
    <section className="panel" aria-labelledby="connect-title">
      <h2 id="connect-title" className="panel__title">
        Control a remote device
      </h2>
      <form className="connect-form" onSubmit={submit}>
        <div className="connect-form__row">
          <label className="field">
            <span className="field__label">Device ID or address</span>
            <input
              className="input input--large"
              placeholder="K7QM-2XAD-4FTR or 192.168.1.31"
              value={address}
              required
              onChange={(e) => setAddress(e.target.value)}
            />
          </label>
          <button type="submit" className="button button--primary" disabled={!address.trim()}>
            Connect
          </button>
        </div>

        <div className="field">
          <span className="field__label" id="method-label">
            How to get in
          </span>
          <div className="segmented" role="radiogroup" aria-labelledby="method-label">
            {METHODS.map((option) => (
              <label key={option.value}>
                <input
                  type="radio"
                  name="method"
                  value={option.value}
                  checked={method === option.value}
                  onChange={() => setMethod(option.value)}
                />
                {option.label}
              </label>
            ))}
          </div>
        </div>

        {method === "password" && (
          <label className="field">
            <span className="field__label">Password of the other device</span>
            <input
              className="input"
              type="password"
              autoComplete="off"
              required
              value={password}
              onChange={(e) => setPassword(e.target.value)}
            />
          </label>
        )}

        <label className="check-line">
          <input
            type="checkbox"
            checked={remember}
            onChange={(e) => setRemember(e.target.checked)}
          />
          Remember this device and warn me if its identity changes
        </label>
      </form>

      <h3 className="panel__title section-gap">On your network</h3>
      {nearby.length === 0 ? (
        <p className="empty">No other CrossDesk devices found on this network yet.</p>
      ) : (
        <ul className="device-list">
          {nearby.map((device) => (
            <li key={device.instance}>
              <button
                type="button"
                className="device-row"
                onClick={() => setAddress(device.deviceId ?? device.addresses[0] ?? "")}
              >
                <span className="device-row__name">
                  {device.name}
                  <small>{platformName(device.platform)}</small>
                </span>
                {device.deviceId && <span className="device-row__id">{device.deviceId}</span>}
              </button>
            </li>
          ))}
        </ul>
      )}

      <h3 className="panel__title section-gap">Recent</h3>
      {saved.length === 0 ? (
        <p className="empty">Devices you connect to appear here.</p>
      ) : (
        <ul className="device-list">
          {saved.map((host) => (
            <li key={host.fingerprint} className="device-list__item">
              <button
                type="button"
                className="device-row"
                onClick={() => {
                  setAddress(host.address);
                  setMethod("trustedDevice");
                }}
              >
                <span className="device-row__name">
                  {host.name}
                  <small>
                    {host.address}, {timeAgo(host.lastConnectedUnix)}
                  </small>
                </span>
                <span className="device-row__id">{host.deviceId}</span>
              </button>
              <button
                type="button"
                className="button button--quiet"
                aria-label={`Forget ${host.name}`}
                onClick={() => void forget(host.fingerprint)}
              >
                Forget
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
