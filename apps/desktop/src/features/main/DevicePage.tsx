import { useState } from "react";

import { useBackend } from "../../api";
import type { ActivityRow, Device } from "../../api/types";
import { Button } from "../../components/Button";
import { CopyButton } from "../../components/CopyButton";
import { DevicePicture } from "../../components/DevicePicture";
import { Group, Problem, Row, Section, Value } from "../../components/Rows";
import { useStart } from "../../look";
import { ForgetDialog } from "../../components/ForgetDialog";
import { PageHeading } from "./PageHeading";
import { useAction } from "../../lib/useAction";

const COPY_WIDTH = 72;
const MOST_VISITS = 4;

interface DevicePageProps {
  device: Device;
  /** When it connected to this computer, the last visit first. */
  visits: ActivityRow[];
  onConnected: () => void;
  onForgotten: () => void;
}

/** Another device that is not connected now. */
export function DevicePage({ device, visits, onConnected, onForgotten }: DevicePageProps) {
  const backend = useBackend();
  const { look } = useStart();
  const { problem, run } = useAction();
  const [isForgetting, setIsForgetting] = useState(false);
  const showsItsVisits = look.canBeSeen && visits.length > 0;
  const isTrusted = look.canBeSeen && device.trusted;

  const connect = async () => {
    if (await run(() => backend.openSession(device.id))) onConnected();
  };

  return (
    <>
      <PageHeading
        title={device.name}
        about={device.about}
        picture={
          <DevicePicture platform={device.platform} lamp={device.near ? "lit" : "dark"} size={40} />
        }
      >
        <Button kind="main" width={88} onClick={() => void connect()}>
          Connect
        </Button>
      </PageHeading>
      <Problem text={problem} />
      <section aria-label="About this device">
        <Group>
          <Row title="ID">
            <Value>{device.id}</Value>
            <CopyButton text={device.id} what="its ID" width={COPY_WIDTH} />
          </Row>
          <Row title="Address">
            <Value>{device.address}</Value>
            <CopyButton text={device.address} what="its address" width={COPY_WIDTH} />
          </Row>
          <Row title="You last connected">
            <Value>{device.last}</Value>
          </Row>
          {look.canBeSeen && (
            <Row title="When it connects to you">
              <Value>{device.rule}</Value>
            </Row>
          )}
        </Group>
      </section>
      {showsItsVisits && (
        <Section title="Visits to this computer">
          <Group>
            {visits.slice(0, MOST_VISITS).map((visit, index) => (
              <Row key={`${visit.at} ${index}`} title={visit.at} hint={visit.note}>
                <Value>{visit.long}</Value>
              </Row>
            ))}
          </Group>
        </Section>
      )}
      {isTrusted && (
        <div>
          <Button onClick={() => void run(() => backend.makeAsk(device.id), "make it ask")}>
            Make it ask
          </Button>
        </div>
      )}
      {device.saved && !isTrusted && (
        <div>
          <Button kind="danger" onClick={() => setIsForgetting(true)}>
            Forget this device…
          </Button>
        </div>
      )}
      {isForgetting && (
        <ForgetDialog
          device={device}
          onClose={() => setIsForgetting(false)}
          onForgotten={() => {
            setIsForgetting(false);
            onForgotten();
          }}
        />
      )}
    </>
  );
}
