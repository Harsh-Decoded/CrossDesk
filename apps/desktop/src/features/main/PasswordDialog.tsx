import { useState } from "react";

import { errorText, useBackend } from "../../api";
import type { Access, AccessState } from "../../api/types";
import { Button } from "../../components/Button";
import { Dialog } from "../../components/Dialog";
import { Checkbox } from "../../components/Fields";
import { Problem } from "../../components/Rows";
import { RightsBoxes } from "../../components/RightsBoxes";
import { useStart } from "../../look";

const BUTTON_WIDTH = 96;

interface PasswordDialogProps {
  /** Who can connect once the password is there. */
  access: Access;
  now: AccessState;
  /** This computer shares its sound. */
  canHear: boolean;
  /** Nothing was changed. */
  onClose: () => void;
  onSaved: () => Promise<void>;
}

export function PasswordDialog(props: PasswordDialogProps) {
  const { access, now, canHear, onClose, onSaved } = props;
  const backend = useBackend();
  const { hasSignInAccess } = useStart();
  const [password, setPassword] = useState("");
  const [repeated, setRepeated] = useState("");
  const [rights, setRights] = useState(now.passwordRights);
  const [beforeSignIn, setBeforeSignIn] = useState(now.signInAccess);
  const [problem, setProblem] = useState<string | null>(null);
  const [isSaving, setIsSaving] = useState(false);

  const type = (set: (text: string) => void) => (text: string) => {
    set(text);
    setProblem(null);
  };

  const save = async () => {
    if (isSaving) return;
    setIsSaving(true);
    try {
      const wrong = await backend.checkPassword(password, repeated);
      setProblem(wrong);
      if (wrong) return;
      // Nobody may get a right that this dialog did not show.
      const shownRights = { ...rights, hear: rights.hear && canHear };
      await backend.setAccess(access, { password, rights: shownRights });
      if (hasSignInAccess && beforeSignIn !== now.signInAccess) {
        await backend.changeSetting({ kind: "signInAccess", value: beforeSignIn });
      }
      await onSaved();
    } catch (error) {
      setProblem(errorText(error));
    } finally {
      setIsSaving(false);
    }
  };

  return (
    <Dialog
      title="Password for this computer"
      text="Anyone who has it can connect while nobody is here. At least 8 characters."
      onCancel={onClose}
      onSubmit={() => void save()}
      buttons={
        <>
          <Button width={BUTTON_WIDTH} onClick={onClose}>
            Cancel
          </Button>
          <Button type="submit" kind="main" width={BUTTON_WIDTH} isBusy={isSaving}>
            Save password
          </Button>
        </>
      }
    >
      <PasswordField label="New password" text={password} onType={type(setPassword)} />
      <PasswordField label="The same again" text={repeated} onType={type(setRepeated)} />
      <Problem text={problem} />
      <RightsBoxes
        legend="With the password they may"
        rights={rights}
        canHear={canHear}
        onChange={setRights}
      >
        {hasSignInAccess && (
          <Checkbox checked={beforeSignIn} onChange={setBeforeSignIn}>
            Connect before anyone signs in to Windows
          </Checkbox>
        )}
      </RightsBoxes>
    </Dialog>
  );
}

interface PasswordFieldProps {
  label: string;
  text: string;
  onType: (text: string) => void;
}

function PasswordField({ label, text, onType }: PasswordFieldProps) {
  return (
    <label className="dialog-field">
      <span>{label}</span>
      <input
        type="password"
        autoComplete="new-password"
        value={text}
        onChange={(event) => onType(event.target.value)}
      />
    </label>
  );
}
