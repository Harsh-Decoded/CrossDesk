import { useBackend } from "../../api";
import type { FileRow, Person } from "../../api/types";
import { Button } from "../../components/Button";
import { DevicePicture } from "../../components/DevicePicture";
import { Switch } from "../../components/Fields";
import { FileProgress } from "../../components/FileProgress";
import { Group, Problem, Row, Section, Value } from "../../components/Rows";
import { useStart } from "../../look";
import { PageHeading } from "./PageHeading";
import { rightsList } from "../../lib/rights";
import { useAction } from "../../lib/useAction";

interface PersonPageProps {
  person: Person;
  files: FileRow[];
}

/** Someone who is connected to this computer now. */
export function PersonPage({ person, files }: PersonPageProps) {
  const backend = useBackend();
  const { words } = useStart();
  const sending = useAction();
  const allowing = useAction();

  const sendFile = async () => {
    const path = await backend.pickFile();
    if (!path) return;
    // Not awaited: it ends when the file is there, and the next one can be chosen before that.
    void sending.run(() => backend.sendFileToPerson(person.sessionId, path), path);
  };

  return (
    <>
      <PageHeading
        title={person.name}
        about={person.about}
        picture={<DevicePicture platform={person.platform} lamp="live" size={40} />}
      >
        <div className="page-heading__buttons">
          <Button
            disabled={!person.rights.files}
            title={person.rights.files ? undefined : "It may not send and receive files now"}
            onClick={() => void sending.run(sendFile)}
          >
            Send a file…
          </Button>
          <Button
            kind="main"
            width={88}
            onClick={() => void sending.run(() => backend.endPerson(person.sessionId), "end")}
          >
            End session
          </Button>
        </div>
      </PageHeading>
      <Problem text={sending.problem} />
      <Section title="What it can do now">
        <Group>
          <Row title="See this screen">
            <Value>Always, while connected</Value>
          </Row>
          {rightsList(words, person.canHear).map(({ right, label }) => (
            <Switch
              key={right}
              title={label}
              on={person.rights[right]}
              onChange={(on) =>
                void allowing.run(() => backend.allowPerson(person.sessionId, right, on), right)
              }
            />
          ))}
        </Group>
        <Problem text={allowing.problem} />
      </Section>
      {files.length > 0 && (
        <Section title="Files">
          <Group>
            {files.map((file) => (
              <PersonFile key={file.id} file={file} />
            ))}
          </Group>
        </Section>
      )}
      <section aria-label="About this device">
        <Group>
          <Row title="ID">
            <Value>{person.deviceId}</Value>
          </Row>
          <Row title="Address">
            <Value>{person.address}</Value>
          </Row>
          <Row title="How it got in">
            <Value>{person.how}</Value>
          </Row>
        </Group>
      </section>
    </>
  );
}

function PersonFile({ file }: { file: FileRow }) {
  const backend = useBackend();
  const { problem, run } = useAction();
  const actions = {
    cancel: () => backend.stopFile(file.id),
    show: () => backend.showFile(file.id),
    close: () => backend.closeFile(file.id),
  };
  return (
    <div className="row">
      <div className="row__label">
        <p>{file.name}</p>
        <p className={file.problem ? "hint danger" : "hint"}>{file.note}</p>
        <Problem text={problem} />
      </div>
      <Button onClick={() => void run(actions[file.action], file.action)}>
        {file.actionLabel}
      </Button>
      {file.busy && <FileProgress percent={file.percent} name={file.name} />}
    </div>
  );
}
