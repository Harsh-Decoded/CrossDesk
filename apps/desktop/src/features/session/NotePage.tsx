import { useLayoutEffect, useState, type FormEvent, type RefObject } from "react";

import { currentWindow } from "../../api/appWindow";
import type { Note, SessionTarget } from "../../api/types";
import { Button } from "../../components/Button";
import { DevicePicture } from "../../components/DevicePicture";
import { ForgetDialog } from "../../components/ForgetDialog";

const BUTTON_WIDTH = 112;

interface NotePageProps {
  target: SessionTarget | null;
  note: Note;
  passwordField: RefObject<HTMLInputElement | null>;
  onConnect: (password: string | null) => void;
}

/** One calm message in the middle: what happens, and what to do next. */
export function NotePage({ target, note, passwordField, onConnect }: NotePageProps) {
  const [isForgetting, setIsForgetting] = useState(false);
  const close = () => void currentWindow().close();
  // Then there is nothing else to do than to type it.
  const needsOnlyPassword = note.password !== null && !note.again && !note.code;
  useLayoutEffect(() => {
    if (needsOnlyPassword) passwordField.current?.focus();
  }, [needsOnlyPassword, passwordField]);

  return (
    <main className="note-page">
      <section className="note" aria-live="polite">
        <DevicePicture
          platform={target?.platform ?? "unknown"}
          lamp={note.isThere ? "lit" : "dark"}
          size={64}
        />
        <div>
          {/* It takes the keyboard only from code, see `useTitleFocus`. */}
          <h2 className="title" tabIndex={-1}>
            {note.title}
          </h2>
          <p className="note__text">{note.text}</p>
        </div>
        {note.busy && <progress className="note__busy" aria-label="Connecting" />}
        {note.code && (
          <div className="note__code">
            <p className="code">{note.code}</p>
            <p className="hint">{note.codeHint}</p>
          </div>
        )}
        {note.password && (
          <PasswordForm
            field={passwordField}
            label={note.password}
            device={target?.name ?? ""}
            // Asking again is the first thing to do then, so it has the strong button.
            isMain={!note.again}
            onConnect={onConnect}
          />
        )}
        <div className="note__buttons">
          {note.again && (
            <Button kind="main" width={BUTTON_WIDTH} onClick={() => onConnect(null)}>
              {note.again}
            </Button>
          )}
          {note.canForget && (
            <Button kind="danger" width={BUTTON_WIDTH} onClick={() => setIsForgetting(true)}>
              Forget this device…
            </Button>
          )}
          <Button width={96} onClick={close}>
            {note.close}
          </Button>
        </div>
      </section>
      {isForgetting && target && (
        <ForgetDialog device={target} onClose={() => setIsForgetting(false)} onForgotten={close} />
      )}
    </main>
  );
}

interface PasswordFormProps {
  field: RefObject<HTMLInputElement | null>;
  label: string;
  device: string;
  isMain: boolean;
  onConnect: (password: string) => void;
}

function PasswordForm({ field, label, device, isMain, onConnect }: PasswordFormProps) {
  const [password, setPassword] = useState("");
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!password) return;
    setPassword("");
    onConnect(password);
  };
  return (
    <form className="note__password" onSubmit={submit}>
      <label>
        <span className="muted">{label}</span>
        <input
          ref={field}
          type="password"
          aria-label={`Password of ${device}`}
          autoComplete="off"
          value={password}
          onChange={(event) => setPassword(event.target.value)}
        />
      </label>
      <Button type="submit" kind={isMain ? "main" : "plain"} width={88}>
        Connect
      </Button>
    </form>
  );
}
