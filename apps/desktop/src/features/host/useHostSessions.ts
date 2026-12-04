import { useCallback, useEffect, useState } from "react";

import { useBackend } from "../../api";
import type { HostSession, Transfer } from "../../api/types";

interface HostState {
  sessions: HostSession[];
  transfers: Transfer[];
  notice: string | null;
  clearNotice: () => void;
}

/** Live list of people connected to this computer, kept in sync with host events. */
export function useHostSessions(): HostState {
  const backend = useBackend();
  const [sessions, setSessions] = useState<HostSession[]>([]);
  const [transfers, setTransfers] = useState<Transfer[]>([]);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    const refresh = () =>
      backend.hostSessions().then((list) => {
        if (active) setSessions(list);
      });
    void refresh();
    const subscription = backend.onHostEvent((event) => {
      switch (event.kind) {
        case "sessionStarted":
          setSessions((list) => [
            ...list.filter((s) => s.sessionId !== event.session.sessionId),
            event.session,
          ]);
          void refresh();
          break;
        case "sessionEnded":
          setSessions((list) => list.filter((s) => s.sessionId !== event.sessionId));
          setNotice(event.reason);
          break;
        case "permissionsChanged":
          setSessions((list) =>
            list.map((s) =>
              s.sessionId === event.sessionId ? { ...s, permissions: event.permissions } : s,
            ),
          );
          break;
        case "authenticationFailed":
          setNotice(`Blocked a failed sign-in from ${event.address}.`);
          break;
        case "transfer":
          setTransfers((list) => upsertTransfer(list, event.transfer));
          break;
      }
    });
    return () => {
      active = false;
      void subscription.then((unsubscribe) => unsubscribe());
    };
  }, [backend]);

  const clearNotice = useCallback(() => setNotice(null), []);
  return { sessions, transfers, notice, clearNotice };
}

export function upsertTransfer(list: Transfer[], transfer: Transfer): Transfer[] {
  const others = list.filter((t) => t.transferId !== transfer.transferId);
  const recentFinished = others.filter((t) => t.state !== "inProgress").slice(-3);
  const running = others.filter((t) => t.state === "inProgress");
  return [...recentFinished, ...running, transfer];
}
