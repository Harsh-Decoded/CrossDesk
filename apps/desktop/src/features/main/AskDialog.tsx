import { useEffect, useRef, useState } from "react";

import { useBackend } from "../../api";
import type { Ask } from "../../api/types";
import { Button } from "../../components/Button";
import { DevicePicture } from "../../components/DevicePicture";
import { Dialog } from "../../components/Dialog";
import { Checkbox } from "../../components/Fields";
import { RightsBoxes } from "../../components/RightsBoxes";

const BUTTON_WIDTH = 96;

/** A click that was on its way to something else hits the new question within this time. */
const TOO_SOON_MS = 500;

/** Someone wants to connect. Closing the question means no. */
export function AskDialog({ ask }: { ask: Ask }) {
  const backend = useBackend();
  const [rights, setRights] = useState(ask.rights);
  const [always, setAlways] = useState(false);
  const shownSince = useRef(Infinity);
  useEffect(() => {
    shownSince.current = performance.now();
  }, []);

  const answer = (allow: boolean) => {
    if (performance.now() - shownSince.current < TOO_SOON_MS) return;
    void backend.answerAsk(ask.id, { allow, rights, always });
  };

  return (
    <Dialog
      title={ask.title}
      text={ask.about}
      picture={<DevicePicture platform={ask.platform} lamp="lit" size={40} />}
      onCancel={() => answer(false)}
      buttons={
        <>
          <Button width={BUTTON_WIDTH} onClick={() => answer(false)}>
            Decline
          </Button>
          <Button kind="main" width={BUTTON_WIDTH} onClick={() => answer(true)}>
            Allow
          </Button>
        </>
      }
    >
      <div className="code-box">
        <span className="code">{ask.code}</span>
        <span className="hint">{ask.codeHint}</span>
      </div>
      <RightsBoxes legend="It may" rights={rights} canHear={ask.canHear} onChange={setRights} />
      <Checkbox checked={always} onChange={setAlways}>
        Let it in without asking from now on
      </Checkbox>
    </Dialog>
  );
}
