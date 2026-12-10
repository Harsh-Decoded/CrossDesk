import { useState, type FormEvent } from "react";

import { useBackend } from "../../api";
import { Dialog } from "../../components/Dialog";
import { errorMessage } from "../../lib/format";

interface Props {
  open: boolean;
  onClose: (saved: boolean) => void;
}

const MIN_LENGTH = 8;

/** Sets the password other devices use for unattended access. */
export function PasswordDialog({ open, onClose }: Props) {
  const backend = useBackend();
  const [password, setPassword] = useState("");
  const [repeat, setRepeat] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const close = (saved: boolean) => {
    setPassword("");
    setRepeat("");
    setError(null);
    onClose(saved);
  };

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (password !== repeat) {
      setError("The two passwords are different.");
      return;
    }
    setSaving(true);
    try {
      await backend.setUnattendedPassword(password);
      close(true);
    } catch (failure) {
      setError(errorMessage(failure));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={open} labelledBy="password-title" onCancel={() => close(false)}>
      <form onSubmit={(event) => void submit(event)}>
        <div className="dialog__body">
          <h2 id="password-title" className="dialog__title">
            Set a password for unattended access
          </h2>
          <p className="field__hint">
            Anyone with this password can connect without someone at this computer approving. Use at
            least {MIN_LENGTH} characters. It is never stored or sent in readable form.
          </p>
          <label className="field">
            <span className="field__label">Password</span>
            <input
              className="input"
              type="password"
              autoComplete="new-password"
              minLength={MIN_LENGTH}
              required
              value={password}
              onChange={(e) => setPassword(e.target.value)}
            />
          </label>
          <label className="field">
            <span className="field__label">Type it again</span>
            <input
              className="input"
              type="password"
              autoComplete="new-password"
              required
              value={repeat}
              onChange={(e) => setRepeat(e.target.value)}
            />
          </label>
          {error && <p className="notice notice--error">{error}</p>}
        </div>
        <div className="dialog__actions">
          <button type="button" className="button" onClick={() => close(false)}>
            Cancel
          </button>
          <button type="submit" className="button button--primary" disabled={saving}>
            {saving ? "Saving…" : "Save password"}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
