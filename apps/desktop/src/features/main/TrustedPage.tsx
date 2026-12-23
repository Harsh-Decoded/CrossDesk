import { useBackend } from "../../api";
import { Button } from "../../components/Button";
import { DevicePicture } from "../../components/DevicePicture";
import { Group, Problem, Row } from "../../components/Rows";
import type { PageProps } from "./MainWindow";
import { BackButton, PageHeading } from "./PageHeading";
import { useAction } from "../../lib/useAction";

/** The devices that are let in without asking. */
export function TrustedPage({ overview, onOpen }: PageProps) {
  const backend = useBackend();
  const { problem, run } = useAction();
  const { trusted, noneTrusted } = overview.devices;
  const about =
    overview.access.choice === "nobody"
      ? noneTrusted
      : "These devices connect also when nobody is here";
  return (
    <>
      <PageHeading
        title="Let in without asking"
        about={about}
        picture={<BackButton onClick={() => onOpen({ page: "self" })} />}
      />
      <Group>
        {trusted.length === 0 && <Row title={noneTrusted} hint="No device gets in by itself." />}
        {trusted.map((device) => (
          <Row
            key={device.id}
            height={60}
            title={device.name}
            hint={`${device.may}. ${device.lastVisit}`}
            picture={
              <DevicePicture
                platform={device.platform}
                lamp={device.near ? "lit" : "dark"}
                size={30}
              />
            }
          >
            <Button
              aria-label={`Make ${device.name} ask`}
              onClick={() => void run(() => backend.makeAsk(device.id), device.id)}
            >
              Make it ask
            </Button>
          </Row>
        ))}
      </Group>
      <Problem text={problem} />
      <p className="muted">To add one, tick “Let it in without asking” when it asks to connect.</p>
    </>
  );
}
