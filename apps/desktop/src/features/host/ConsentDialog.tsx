import { useEffect, useRef, useState } from "react";

import { useBackend } from "../../api";
import type { ConsentRequest, Permissions } from "../../api/types";
import { Dialog } from "../../components/Dialog";
import { PermissionChecks } from "../../components/PermissionChecks";
import { platformName } from "../../lib/format";

export function ConsentDialog() {
  const backend = useBackend();
  const [queue, setQueue] = useState<ConsentRequest[]>([]);
  const request = queue[0];
  // By id: the core may already have closed this request, and the next one is not answered.
  const remove = (requestId: string) =>
    setQueue((list) => list.filter((pending) => pending.requestId !== requestId));

  useEffect(() => {
    const subscription = backend.onConsentRequest((incoming) =>
      setQueue((list) => [...list, incoming]),
    );
    return () => void subscription.then((unsubscribe) => unsubscribe());
  }, [backend]);

  // The core closes requests that nobody waits for any more: the other device gave up, or
  // nobody answered within a minute.
  useEffect(() => {
    const subscription = backend.onConsentClosed((requestId) =>
      setQueue((list) => list.filter((pending) => pending.requestId !== requestId)),
    );
    return () => void subscription.then((unsubscribe) => unsubscribe());
  }, [backend]);

  const decline = () => {
    if (!request) return;
    const answer = { allow: false, permissions: request.requested, trustDevice: false };
    void backend.answerConsent(request.requestId, answer).catch(() => undefined);
    remove(request.requestId);
  };

  return (
    <Dialog open={request !== undefined} labelledBy="consent-title" onCancel={decline}>
      {request && (
        <ConsentForm
          key={request.requestId}
          request={request}
          onAnswered={() => remove(request.requestId)}
        />
      )}
    </Dialog>
  );
}

function ConsentForm({ request, onAnswered }: { request: ConsentRequest; onAnswered: () => void }) {
  const backend = useBackend();
  const [permissions, setPermissions] = useState<Permissions>(request.requested);
  const [trustDevice, setTrustDevice] = useState(false);
  const titleRef = useRef<HTMLHeadingElement>(null);

  // Start on the question itself, so Enter cannot approve by accident.
  useEffect(() => titleRef.current?.focus(), []);

  const answer = async (allow: boolean) => {
    await backend
      .answerConsent(request.requestId, { allow, permissions, trustDevice: allow && trustDevice })
      .catch(() => undefined);
    onAnswered();
  };

  return (
    <>
      <div className="dialog__body">
        <h2 id="consent-title" className="dialog__title" ref={titleRef} tabIndex={-1}>
          {request.viewer.name} wants to connect to this computer
        </h2>
        <p className="field__hint">
          {platformName(request.viewer.platform)} device {request.viewer.deviceId}, from{" "}
          {request.address}
        </p>
        <div className="code-match">
          <span className="field__hint">The other person should see the same code:</span>
          <span className="code-match__value">{request.shortAuthCode}</span>
          <span className="field__hint">
            If the codes differ, decline. Someone may be listening in.
          </span>
        </div>
        <PermissionChecks legend="Allow them to" value={permissions} onChange={setPermissions} />
        <label className="check-line">
          <input
            type="checkbox"
            checked={trustDevice}
            onChange={(event) => setTrustDevice(event.target.checked)}
          />
          Let this device connect later without asking
        </label>
      </div>
      <div className="dialog__actions">
        <button type="button" className="button" onClick={() => void answer(false)}>
          Decline
        </button>
        <button type="button" className="button button--primary" onClick={() => void answer(true)}>
          Allow
        </button>
      </div>
    </>
  );
}
