import { useState } from "react";

import { useBackend } from "../../api";
import type { UpdateInfo } from "../../api/types";
import { errorMessage } from "../../lib/format";

type Status =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "current" }
  | { kind: "available"; update: UpdateInfo }
  | { kind: "installing" }
  | { kind: "error"; message: string };

/** Updates are signed; the app refuses any download whose signature does not match. */
export function UpdatesPanel() {
  const backend = useBackend();
  const [status, setStatus] = useState<Status>({ kind: "idle" });

  const check = async () => {
    setStatus({ kind: "checking" });
    try {
      const update = await backend.checkForUpdate();
      setStatus(update ? { kind: "available", update } : { kind: "current" });
    } catch (failure) {
      setStatus({ kind: "error", message: errorMessage(failure) });
    }
  };

  const install = async () => {
    setStatus({ kind: "installing" });
    try {
      await backend.installUpdate();
    } catch (failure) {
      setStatus({ kind: "error", message: errorMessage(failure) });
    }
  };

  return (
    <section className="panel" aria-labelledby="settings-updates">
      <h2 id="settings-updates" className="panel__title">
        Updates
      </h2>
      <p role="status">{describe(status)}</p>
      <div className="connect-form__row">
        {status.kind === "available" ? (
          <button type="button" className="button button--primary" onClick={() => void install()}>
            Install {status.update.version} and restart
          </button>
        ) : (
          <button
            type="button"
            className="button"
            disabled={status.kind === "checking" || status.kind === "installing"}
            onClick={() => void check()}
          >
            Check for updates
          </button>
        )}
      </div>
    </section>
  );
}

function describe(status: Status): string {
  switch (status.kind) {
    case "idle":
      return "CrossDesk only installs updates signed by the CrossDesk team.";
    case "checking":
      return "Checking for updates…";
    case "current":
      return "CrossDesk is up to date.";
    case "available":
      return `Version ${status.update.version} is ready to install.`;
    case "installing":
      return "Downloading and checking the signature…";
    case "error":
      return status.message;
  }
}
