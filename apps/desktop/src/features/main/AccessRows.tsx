import { useRef, useState } from "react";

import { useBackend } from "../../api";
import type { Access } from "../../api/types";
import { Button } from "../../components/Button";
import { Select } from "../../components/Fields";
import { Group, Row, Value } from "../../components/Rows";
import { useStart } from "../../look";
import type { PageProps } from "./MainWindow";
import { PasswordDialog } from "./PasswordDialog";
import { useAction } from "../../lib/useAction";

const BUTTON_WIDTH = 88;
const NEEDS_PASSWORD: Access[] = ["askOrPassword", "onlyPassword"];

/** "Who can connect": the choice, the password if it needs one, and the trusted devices. */
export function AccessRows({ overview, onOpen, renew }: PageProps) {
  const backend = useBackend();
  const { words } = useStart();
  const { access, devices } = overview;
  /** The choice that waits for a password to be made up. */
  const [passwordFor, setPasswordFor] = useState<Access | null>(null);
  /** What was just picked, until the core says the same. */
  const [picked, setPicked] = useState<Access | null>(null);
  /** The last pick, while the core is busy with it or with the one before. */
  const lastPick = useRef<Access | null>(null);
  const { problem, run } = useAction();

  const choice = picked ?? access.choice;
  const meaning = words.access.find((entry) => entry.access === choice);
  const needsPassword = NEEDS_PASSWORD.includes(choice);

  const pick = async (next: Access) => {
    if (NEEDS_PASSWORD.includes(next) && !access.passwordSet) {
      setPasswordFor(next);
      return;
    }
    setPicked(next);
    const isSaving = lastPick.current !== null;
    lastPick.current = next;
    if (!isSaving) await saveLastPick();
  };

  /** One after the other: the core promises no order to those who ask at the same time. */
  const saveLastPick = async () => {
    let saved: Access | null = null;
    while (lastPick.current !== null && lastPick.current !== saved) {
      const next: Access = lastPick.current;
      await run(() => backend.setAccess(next));
      saved = next;
    }
    await renew().catch(() => undefined);
    lastPick.current = null;
    setPicked(null);
  };

  return (
    <>
      <Group>
        <Row height={56} title={meaning?.meaning} hint={meaning?.detail} problem={problem}>
          <Select
            label="Who can connect"
            value={passwordFor ?? choice}
            options={words.access.map((entry) => ({ id: entry.access, label: entry.label }))}
            onChange={(next) => void pick(next)}
          />
        </Row>
        {needsPassword && (
          <Row title="Password" hint={access.passwordText}>
            <Button width={BUTTON_WIDTH} onClick={() => setPasswordFor(choice)}>
              Change…
            </Button>
          </Row>
        )}
        <Row title="Let in without asking">
          <Value>{devices.trustedSummary}</Value>
          <Button width={BUTTON_WIDTH} onClick={() => onOpen({ page: "trusted" })}>
            Show
          </Button>
        </Row>
      </Group>
      {passwordFor && (
        <PasswordDialog
          access={passwordFor}
          now={access}
          canHear={overview.settings.shareSound}
          onClose={() => setPasswordFor(null)}
          onSaved={async () => {
            await renew().catch(() => undefined);
            setPasswordFor(null);
          }}
        />
      )}
    </>
  );
}
