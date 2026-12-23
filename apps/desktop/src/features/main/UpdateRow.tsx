import { useState } from "react";

import { useBackend } from "../../api";
import type { UpdateState } from "../../api/types";
import { Button } from "../../components/Button";
import { Row } from "../../components/Rows";
import { useStart } from "../../look";
import { useAction } from "../../lib/useAction";

interface UpdateRowProps {
  update: UpdateState;
  /** Asks the core again, and waits for the answer. */
  renew: () => Promise<void>;
}

export function UpdateRow({ update, renew }: UpdateRowProps) {
  const backend = useBackend();
  const { look, version } = useStart();
  const { problem, run } = useAction();
  const [isBusy, setIsBusy] = useState(false);
  const app = `${look.company} ${version}`;

  const act = async (action: () => Promise<void>) => {
    setIsBusy(true);
    await run(action);
    await renew().catch(() => undefined);
    setIsBusy(false);
  };

  if (update.kind === "ready") {
    return (
      <Row
        title={`Version ${update.value} is ready`}
        hint="Its signature is checked before it is installed"
        problem={problem}
      >
        <Button
          kind="main"
          disabled={isBusy}
          onClick={() => void act(() => backend.installUpdate())}
        >
          {isBusy ? "Installing…" : "Install and restart"}
        </Button>
      </Row>
    );
  }
  return (
    <Row
      // Without an answer of the update server the app cannot know that it is up to date.
      title={update.kind === "upToDate" ? `${app} is up to date` : app}
      hint="Only updates with a valid signature are installed"
      problem={problem}
    >
      <Button disabled={isBusy} onClick={() => void act(() => backend.checkForUpdate())}>
        {isBusy ? "Checking…" : "Check now"}
      </Button>
    </Row>
  );
}
