import { useState, type FormEvent } from "react";

import type { ConnectRequest } from "../../api/types";
import { connectRequest } from "../../lib/connect";

interface Props {
  onConnect: (request: ConnectRequest) => void;
}

/** Connect to another device by device ID or address. Each session opens its own window. */
export function ConnectPanel({ onConnect }: Props) {
  const [address, setAddress] = useState("");
  const [password, setPassword] = useState("");

  const submit = (event: FormEvent) => {
    event.preventDefault();
    onConnect(connectRequest(address, password));
    setPassword("");
  };

  return (
    <section className="panel" aria-labelledby="connect-title">
      <h2 id="connect-title" className="panel__title">
        Control a remote device
      </h2>
      <form className="connect-form" onSubmit={submit}>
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
        <label className="field">
          <span className="field__label">Password (optional)</span>
          <input
            className="input"
            type="password"
            autoComplete="off"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
          />
          <span className="field__hint">
            Without a password, the other person is asked to allow it. Devices they trust connect at
            once.
          </span>
        </label>
        <button
          type="submit"
          className="button button--primary button--wide"
          disabled={!address.trim()}
        >
          Connect
        </button>
      </form>
    </section>
  );
}
