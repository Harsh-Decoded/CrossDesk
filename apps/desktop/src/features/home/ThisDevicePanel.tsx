import { Fragment, useState } from "react";

import { useBackend } from "../../api";
import type { Overview } from "../../api/types";
import { Switch } from "../../components/Switch";
import { errorMessage, platformName } from "../../lib/format";
import { PasswordDialog } from "./PasswordDialog";

interface Props {
  overview: Overview;
  onChanged: () => void;
  onMessage: (message: string) => void;
}

function DeviceId({ value }: { value: string }) {
  const groups = value.split("-");
  return (
    <p className="plate__id" aria-label={`Device ID ${groups.join(" ")}`}>
      {groups.map((group, index) => (
        <Fragment key={index}>
          {index > 0 && <span aria-hidden="true">-</span>}
          {group}
        </Fragment>
      ))}
    </p>
  );
}

/** What other people need to reach this computer, and whether they may. */
export function ThisDevicePanel({ overview, onChanged, onMessage }: Props) {
  const backend = useBackend();
  const [passwordOpen, setPasswordOpen] = useState(false);
  const address = overview.addresses[0];

  const run = (action: Promise<void>, done: string) =>
    action
      .then(() => {
        onMessage(done);
        onChanged();
      })
      .catch((error: unknown) => onMessage(errorMessage(error)));

  return (
    <section className="panel plate" aria-labelledby="this-device-title">
      <h2 id="this-device-title" className="panel__title">
        This computer
      </h2>
      <DeviceId value={overview.deviceId} />
      <p className="plate__meta">
        {overview.deviceName}, {platformName(overview.platform)}
        {address && (
          <>
            <br />
            Reach it at{" "}
            <span className="plate__address">
              {address}:{overview.port}
            </span>
          </>
        )}
      </p>
      {overview.warning && <p className="notice">{overview.warning}</p>}

      <div className="plate__rows">
        <Switch
          label="Let others connect"
          hint={
            overview.hosting
              ? "Devices on your network can ask to see this screen."
              : "Nobody can connect to this computer."
          }
          checked={overview.hosting}
          onChange={(enabled) =>
            void run(
              backend.setHosting(enabled),
              enabled ? "This computer accepts connections." : "Connections are off.",
            )
          }
        />
        <div className="field">
          <span className="field__label">Unattended access</span>
          <span className="field__hint">
            {overview.unattendedEnabled
              ? "On. Devices that know the password can connect without approval."
              : "Off. Someone at this computer must approve each connection."}
          </span>
          <div className="inline-actions">
            <button type="button" className="button" onClick={() => setPasswordOpen(true)}>
              {overview.unattendedEnabled ? "Change password" : "Set a password"}
            </button>
            {overview.unattendedEnabled && (
              <button
                type="button"
                className="button button--quiet"
                onClick={() =>
                  void run(backend.clearUnattendedPassword(), "Unattended access is off.")
                }
              >
                Turn off
              </button>
            )}
          </div>
        </div>
      </div>

      <PasswordDialog
        open={passwordOpen}
        onClose={(saved) => {
          setPasswordOpen(false);
          if (saved) {
            onMessage("Password saved. Unattended access is on.");
            onChanged();
          }
        }}
      />
    </section>
  );
}
