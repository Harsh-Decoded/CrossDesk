import { useCallback, useEffect, useState } from "react";

import { useBackend } from "../../api";
import type { Settings } from "../../api/types";
import { PermissionChecks } from "../../components/PermissionChecks";
import { Switch } from "../../components/Switch";
import { errorMessage } from "../../lib/format";
import { AppearancePanel } from "./AppearancePanel";
import { UpdatesPanel } from "./UpdatesPanel";

/** Every change is saved at once: switches when flipped, text fields when you leave them. */
export function SettingsPage() {
  const backend = useBackend();
  const [settings, setSettings] = useState<Settings | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(() => void backend.getSettings().then(setSettings), [backend]);
  useEffect(reload, [reload]);

  if (!settings) return null;

  const save = async (next: Settings) => {
    setSettings(next);
    setError(null);
    try {
      await backend.saveSettings(next);
    } catch (failure) {
      setError(errorMessage(failure));
      reload();
    }
  };
  const change = (patch: Partial<Settings>) => void save({ ...settings, ...patch });
  const edit = (patch: Partial<Settings>) => setSettings({ ...settings, ...patch });
  const saveEdits = () => void save(settings);

  const chooseFolder = async () => {
    const folder = await backend.pickFolder();
    if (folder) change({ downloadFolder: folder });
  };

  return (
    <div className="page settings">
      <div>
        <h1 className="page-title">Settings</h1>
        <p className="page-intro">Changes are saved and applied right away.</p>
      </div>
      {error && (
        <p className="notice notice--error" role="alert">
          {error}
        </p>
      )}

      <section className="panel" aria-labelledby="settings-device">
        <h2 id="settings-device" className="panel__title">
          This device
        </h2>
        <label className="field">
          <span className="field__label">Name shown to others</span>
          <input
            className="input"
            maxLength={64}
            required
            value={settings.deviceName}
            onChange={(e) => edit({ deviceName: e.target.value })}
            onBlur={saveEdits}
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
            onChange={(e) => edit({ port: Number(e.target.value) })}
            onBlur={saveEdits}
          />
          <span className="field__hint">
            UDP port for incoming connections. The default is 46464.
          </span>
        </label>
        <Switch
          label="Start CrossDesk when I sign in"
          hint="It starts in the tray, so others can reach this computer before you open it."
          checked={settings.launchAtStartup}
          onChange={(launchAtStartup) => change({ launchAtStartup })}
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
          onChange={(allowAttended) => change({ allowAttended })}
        />
        <PermissionChecks
          legend="With the unattended password, people may"
          value={settings.unattendedPermissions}
          onChange={(unattendedPermissions) => change({ unattendedPermissions })}
        />
        {settings.signInAccessAvailable && (
          <Switch
            label="Let people connect before anyone signs in"
            hint="People with the unattended password, and devices you trust, can reach the Windows sign-in screen of this PC. Clipboard and files stay off until someone has signed in."
            checked={settings.signInAccess}
            onChange={(signInAccess) => change({ signInAccess })}
          />
        )}
      </section>

      <section className="panel" aria-labelledby="settings-sharing">
        <h2 id="settings-sharing" className="panel__title">
          Sharing
        </h2>
        <Switch
          label="Share the clipboard"
          hint="Text you copy on one device can be pasted on the other."
          checked={settings.clipboardEnabled}
          onChange={(clipboardEnabled) => change({ clipboardEnabled })}
        />
        <Switch
          label="Allow file transfers"
          checked={settings.fileTransferEnabled}
          onChange={(fileTransferEnabled) => change({ fileTransferEnabled })}
        />
        <div className="field">
          <span className="field__label">Save received files to</span>
          <div className="input-with-button">
            <input
              className="input"
              aria-label="Download folder"
              value={settings.downloadFolder}
              onChange={(e) => edit({ downloadFolder: e.target.value })}
              onBlur={saveEdits}
            />
            <button type="button" className="button" onClick={() => void chooseFolder()}>
              Choose…
            </button>
          </div>
        </div>
      </section>

      <AppearancePanel />
      <UpdatesPanel />
      <AboutPanel />
    </div>
  );
}

/** Same wording on every platform. The Cisco line is required by Cisco's licence. */
function AboutPanel() {
  return (
    <section className="panel" aria-labelledby="settings-about">
      <h2 id="settings-about" className="panel__title">
        About
      </h2>
      <p>CrossDesk {__APP_VERSION__}</p>
      <p className="field__hint">Icons from Lucide (ISC licence).</p>
      <p className="field__hint">OpenH264 Video Codec provided by Cisco Systems, Inc.</p>
    </section>
  );
}
