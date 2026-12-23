import { CopyButton } from "../../components/CopyButton";
import { DevicePicture } from "../../components/DevicePicture";
import { Icon } from "../../components/Icon";
import { Group, Row, Section, Value } from "../../components/Rows";
import { useStart } from "../../look";
import { AccessRows } from "./AccessRows";
import type { PageProps } from "./MainWindow";
import { PageHeading } from "./PageHeading";
import { RecentVisits } from "./RecentVisits";
import { VisitChart } from "./VisitChart";

const COPY_WIDTH = 88;

export function ThisComputerPage({ overview, onOpen, renew }: PageProps) {
  const { words } = useStart();
  const { here, access, activity } = overview;
  const canBeReached = access.choice !== "nobody" && !access.problem;
  const address = here.addresses[0] ?? "";
  const hasVisits = activity.recent.length > 0;

  return (
    <>
      <PageHeading
        title={here.name}
        about={here.about}
        picture={<DevicePicture platform={here.platform} lamp="lit" size={40} />}
      />
      {access.problem && (
        <div role="alert">
          <Group>
            <Row
              height={60}
              title={access.problem.title}
              hint={access.problem.text}
              picture={<Icon name="warning" size={22} stroke={1.6} className="danger" />}
            />
          </Group>
        </div>
      )}
      <section aria-label="Your ID">
        <Group>
          <Row height={64} title="Your ID" hint="Give it to the person who needs this screen">
            <p className={canBeReached ? "code own-id" : "code own-id own-id--unused"}>{here.id}</p>
            <CopyButton kind="main" text={here.id} what="your ID" width={COPY_WIDTH} />
          </Row>
          <Row title="Address on your network">
            <Value>{address || words.noNetwork}</Value>
            {address && <CopyButton text={address} what="your address" width={COPY_WIDTH} />}
          </Row>
        </Group>
      </section>
      <Section title="Who can connect">
        <AccessRows overview={overview} onOpen={onOpen} renew={renew} />
      </Section>
      <Section
        title="Visits"
        link={
          activity.rows.length > 0 && (
            <button
              type="button"
              className="text-button"
              onClick={() => onOpen({ page: "activity" })}
            >
              All activity
            </button>
          )
        }
      >
        <Group>
          {hasVisits ? (
            <>
              <VisitChart activity={activity} />
              <RecentVisits rows={activity.recent} />
            </>
          ) : (
            <Row
              title="Nobody has connected yet"
              hint="Every visit is listed here, with its time and length."
            />
          )}
        </Group>
      </Section>
    </>
  );
}
