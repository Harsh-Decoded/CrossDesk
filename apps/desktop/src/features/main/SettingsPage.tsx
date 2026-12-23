import { useState } from "react";

import { useBackend } from "../../api";
import type { Change } from "../../api/types";
import { Button } from "../../components/Button";
import { Select, Switch } from "../../components/Fields";
import { Group, Row, Section, Value } from "../../components/Rows";
import { useStart } from "../../look";
import type { PageProps } from "./MainWindow";
import { PageHeading } from "./PageHeading";
import { SavedTextField } from "./SavedTextField";
import { UpdateRow } from "./UpdateRow";
import { useAction } from "../../lib/useAction";

const BUTTON_WIDTH = 88;
const CISCO = "OpenH264 Video Codec provided by Cisco Systems, Inc.";

/** Every change works at once. What cannot be saved goes back to what it was, and says so. */
export function SettingsPage({ overview, renew }: PageProps) {
  const backend = useBackend();
  const { look, words, version } = useStart();
  const { settings, here } = overview;
  const saving = useSaving(renew);
  const privacy = useAction();

  const pickFolder = async () => {
    const folder = await backend.pickFolder();
    if (folder) await saving.save({ kind: "downloadFolder", value: folder });
  };

  return (
    <>
      <PageHeading title="Settings" about="Every change works at once" />
      <Section title="This computer">
        <Group>
          <Row title="Name shown to others" problem={saving.problemOf("deviceName")}>
            <SavedTextField
              label="Name shown to others"
              value={here.name}
              width={240}
              onSave={(value) => saving.save({ kind: "deviceName", value })}
            />
          </Row>
          {look.canBeSeen && (
            <Switch
              title="Start when I sign in"
              hint="It waits in the tray, so others can reach this computer"
              problem={saving.problemOf("startAtSignIn")}
              on={saving.valueOf("startAtSignIn", settings.startAtSignIn)}
              onChange={(value) => void saving.save({ kind: "startAtSignIn", value })}
            />
          )}
        </Group>
      </Section>
      <Section title="Sharing">
        <Group>
          <Switch
            title={words.mayClipboard}
            hint="Text copied on one device can be pasted on the other"
            problem={saving.problemOf("shareClipboard")}
            on={saving.valueOf("shareClipboard", settings.shareClipboard)}
            onChange={(value) => void saving.save({ kind: "shareClipboard", value })}
          />
          <Switch
            title={words.mayFiles}
            problem={saving.problemOf("shareFiles")}
            on={saving.valueOf("shareFiles", settings.shareFiles)}
            onChange={(value) => void saving.save({ kind: "shareFiles", value })}
          />
          <Row title="Save received files in" problem={saving.problemOf("downloadFolder")}>
            <Value>
              <span title={settings.downloadFolder}>{folderName(settings.downloadFolder)}</span>
            </Value>
            <Button width={BUTTON_WIDTH} onClick={() => void pickFolder()}>
              Choose…
            </Button>
          </Row>
        </Group>
      </Section>
      <Section title="Appearance">
        <Group>
          <Row title="Theme" problem={saving.problemOf("theme")}>
            <Select
              label="Theme"
              value={saving.valueOf("theme", settings.theme)}
              options={words.themes}
              onChange={(value) => void saving.save({ kind: "theme", value })}
            />
          </Row>
        </Group>
      </Section>
      {look.canBeSeen && (
        <Section title="Network">
          <Group>
            <Row
              title="Port"
              hint="UDP port for incoming connections, normally 46464"
              problem={saving.problemOf("port")}
            >
              <SavedTextField
                label="Port"
                value={String(settings.port)}
                width={96}
                onSave={(value) => saving.save({ kind: "port", value })}
              />
            </Row>
          </Group>
        </Section>
      )}
      <Section title="Updates">
        <Group>
          <UpdateRow update={overview.update} renew={renew} />
        </Group>
      </Section>
      <Section title="About">
        <Group>
          <Row title={`${look.company} ${version}`} hint={CISCO} />
          {look.privacy && (
            <Row title="Privacy policy" hint={look.privacy} problem={privacy.problem}>
              <Button
                width={BUTTON_WIDTH}
                onClick={() => void privacy.run(() => backend.openPrivacy())}
              >
                Open
              </Button>
            </Row>
          )}
        </Group>
      </Section>
    </>
  );
}

/** "/home/sam/Downloads" is shown as "Downloads". */
function folderName(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
}

/** Saves one setting at a time, and shows its new value while the core works on it. */
function useSaving(renew: () => Promise<void>) {
  const backend = useBackend();
  const { problem, run } = useAction();
  const [change, setChange] = useState<Change | null>(null);
  const [isBusy, setIsBusy] = useState(false);

  const save = async (next: Change) => {
    setChange(next);
    setIsBusy(true);
    const saved = await run(() => backend.changeSetting(next));
    await renew().catch(() => undefined);
    setIsBusy(false);
    return saved;
  };
  /** What was just chosen, until the overview has the same. */
  const valueOf = <Kind extends Change["kind"]>(
    kind: Kind,
    now: Extract<Change, { kind: Kind }>["value"],
  ) =>
    isBusy && change?.kind === kind
      ? (change.value as Extract<Change, { kind: Kind }>["value"])
      : now;
  const problemOf = (kind: Change["kind"]) => (change?.kind === kind ? problem : null);
  return { save, valueOf, problemOf };
}
