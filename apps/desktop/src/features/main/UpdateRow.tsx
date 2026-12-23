import { useState } from "react";

import { useBackend } from "../../api";
import { Button } from "../../components/Button";
import { Row } from "../../components/Rows";
import { useStart } from "../../look";
import { useAction } from "../../lib/useAction";

/** `ready` is the number of a newer version that can be installed. */
export function UpdateRow({ ready }: { ready: string | null }) {
  const backend = useBackend();
  const { look, version } = useStart();
  const { problem, run } = useAction();
  const [found, setFound] = useState<string | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const newer = ready ?? found;

  const act = async (action: () => Promise<void>) => {
    setIsBusy(true);
    await run(action);
    setIsBusy(false);
  };

  if (newer) {
    return (
      <Row
        title={`Version ${newer} is ready`}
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
      title={`${look.company} ${version} is up to date`}
      hint="Only updates with a valid signature are installed"
      problem={problem}
    >
      <Button
        disabled={isBusy}
        onClick={() => void act(async () => setFound(await backend.checkForUpdate()))}
      >
        {isBusy ? "Checking…" : "Check now"}
      </Button>
    </Row>
  );
}
