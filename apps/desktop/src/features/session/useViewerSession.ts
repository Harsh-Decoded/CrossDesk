import { useCallback, useRef, useState } from "react";

import { useBackend } from "../../api";
import type {
  ConnectRequest,
  Permissions,
  Transfer,
  ViewerEvent,
  ViewerSessionInfo,
} from "../../api/types";
import { errorMessage } from "../../lib/format";
import { canDecodeH264 } from "../../lib/renderer";
import { upsertTransfer } from "../host/useHostSessions";

export type ViewerState =
  | { phase: "idle" }
  | { phase: "connecting"; address: string }
  | { phase: "awaiting"; address: string; code: string }
  | { phase: "live"; info: ViewerSessionInfo; permissions: Permissions };

type FrameSink = (frame: ArrayBuffer) => void;

/** Owns one outgoing remote session: connect, events, frames, disconnect. */
export function useViewerSession() {
  const backend = useBackend();
  const [state, setState] = useState<ViewerState>({ phase: "idle" });
  const [transfers, setTransfers] = useState<Transfer[]>([]);
  const [message, setMessage] = useState<string | null>(null);
  const frameSink = useRef<FrameSink | null>(null);
  const sessionId = useRef<string | null>(null);
  const attempt = useRef(0);

  const handleEvent = useCallback((event: ViewerEvent) => {
    switch (event.kind) {
      case "awaitingApproval":
        setState((current) =>
          current.phase === "connecting"
            ? { phase: "awaiting", address: current.address, code: event.shortAuthCode }
            : current,
        );
        break;
      case "permissionsChanged":
        setState((current) =>
          current.phase === "live" ? { ...current, permissions: event.permissions } : current,
        );
        break;
      case "clipboardReceived":
        break;
      case "disconnected":
        sessionId.current = null;
        setState({ phase: "idle" });
        setMessage(event.reason);
        break;
      case "transfer":
        setTransfers((list) => upsertTransfer(list, event.transfer));
        break;
    }
  }, []);

  const connect = useCallback(
    async (request: Omit<ConnectRequest, "decodeInCore">) => {
      const thisAttempt = ++attempt.current;
      setMessage(null);
      setTransfers([]);
      setState({ phase: "connecting", address: request.address });
      try {
        const decodeInCore = !(await canDecodeH264());
        const info = await backend.connect({ ...request, decodeInCore }, handleEvent, (frame) =>
          frameSink.current?.(frame),
        );
        if (thisAttempt !== attempt.current) {
          // The user cancelled while we were connecting.
          void backend.disconnect(info.sessionId).catch(() => undefined);
          return;
        }
        sessionId.current = info.sessionId;
        setState({ phase: "live", info, permissions: info.permissions });
      } catch (error) {
        if (thisAttempt !== attempt.current) return;
        setState({ phase: "idle" });
        setMessage(errorMessage(error));
      }
    },
    [backend, handleEvent],
  );

  const disconnect = useCallback(() => {
    attempt.current++;
    const id = sessionId.current;
    sessionId.current = null;
    setState({ phase: "idle" });
    if (id) void backend.disconnect(id).catch(() => undefined);
  }, [backend]);

  const attachFrames = useCallback((sink: FrameSink | null) => {
    frameSink.current = sink;
  }, []);

  return { state, transfers, message, setMessage, connect, disconnect, attachFrames };
}
