import { useEffect, useState, type FormEvent } from "react";

import { useBackend } from "../../api";
import type { Settings } from "../../api/types";
import { PermissionChecks } from "../../components/PermissionChecks";
import { Switch } from "../../components/Switch";
import { errorMessage } from "../../lib/format";
import { UpdatesPanel } from "./UpdatesPanel";

export function SettingsPage({ onMessage }: { onMessage: (message: string) => void }) {
  const backend = useBackend();
  const [settings, setSettings] = useState<Settings | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void backend.getSettings().then(setSettings);
  }, [backend]);

  if (!settings) return null;
  const update = (change: Partial<Settings>) => setSettings({ ...settings, ...change });

  const save = async (event: FormEvent) => {
    event.preventDefault();
    setError(null);
    try {
      await backend.saveSettings(settings);
      onMessage("Settings saved.");
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  const chooseFolder = async () => {
    const folder = await backend.pickFolder();
    if (folder) update({ downloadFolder: folder });
  };

  return (
    <div className="page">
      <form className="settings" onSubmit={(event) => void save(event)}>
        <div>
          <h1 className="page-title">Settings</h1>
          <p className="page-intro">Changes apply right away to new and running sessions.</p>
        </div>

        <section className="panel" aria-labelledby="settings-device">
          <h2 id="settings-device" className="panel__title">
            This computer
          </h2>
          <label className="field">
            <span className="field__label">Name shown to others</span>
            <input
              className="input"
              maxLength={64}
              required
              value={settings.deviceName}
              onChange={(e) => update({ deviceName: e.target.value })}
            />
          </label>
          <label className="field">
            <span className="field__label">Port</span>
            <input
              className="input"
              type="number"
              min={1024}
              max={65535}
              required
              value={settings.port}
              onChange={(e) => update({ port: Number(e.target.value) })}
            />
            <span className="field__hint">
              UDP port for incoming connections. The default is 46464.
            </span>
          </label>
          <Switch
            label="Start CrossDesk when I sign in"
            hint="Needed if you want to reach this computer before opening the app."
            checked={settings.launchAtStartup}
            onChange={(launchAtStartup) => update({ launchAtStartup })}
          />
        </section>

        <section className="panel" aria-labelledby="settings-access">
          <h2 id="settings-access" className="panel__title">
            Who can connect
          </h2>
          <Switch
            label="Let people ask to join"
            hint="You approve each request on this screen."
            checked={settings.allowAttended}
            onChange={(allowAttended) => update({ allowAttended })}
          />
          <PermissionChecks
            legend="With the unattended password, people may"
            value={settings.unattendedPermissions}
            onChange={(unattendedPermissions) => update({ unattendedPermissions })}
          />
        </section>

        <section className="panel" aria-labelledby="settings-sharing">
          <h2 id="settings-sharing" className="panel__title">
            Sharing
          </h2>
          <Switch
            label="Share the clipboard"
            hint="Text you copy on one computer can be pasted on the other."
            checked={settings.clipboardEnabled}
            onChange={(clipboardEnabled) => update({ clipboardEnabled })}
          />
          <Switch
            label="Allow file transfers"
            checked={settings.fileTransferEnabled}
            onChange={(fileTransferEnabled) => update({ fileTransferEnabled })}
          />
          <div className="field">
            <span className="field__label">Save received files to</span>
            <div className="connect-form__row">
              <input
                className="input"
                aria-label="Download folder"
                value={settings.downloadFolder}
                onChange={(e) => update({ downloadFolder: e.target.value })}
              />
              <button type="button" className="button" onClick={() => void chooseFolder()}>
                Choose…
              </button>
            </div>
          </div>
        </section>

        {error && <p className="notice notice--error">{error}</p>}
        <div>
          <button type="submit" className="button button--primary">
            Save settings
          </button>
        </div>
      </form>
      <div className="settings settings--after-form">
        <UpdatesPanel />
        <section className="panel" aria-labelledby="settings-about">
          <h2 id="settings-about" className="panel__title">
            About
          </h2>
          <p>
            OpenH264 Video Codec provided by Cisco Systems, Inc. CrossDesk downloads it from Cisco
            the first time you share your screen.
          </p>
        </section>
      </div>
    </div>
  );
}
