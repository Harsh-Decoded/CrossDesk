import { useCallback, useEffect, useRef, useState } from "react";

import { useBackend } from "../../api";
import type { Permissions, Transfer, ViewerEvent, ViewerSessionInfo } from "../../api/types";
import { errorMessage } from "../../lib/format";
import { canDecodeH264 } from "../../lib/renderer";
import { upsertTransfer } from "../host/useHostSessions";

export type ViewerState =
  | { phase: "connecting"; target: string }
  | { phase: "awaiting"; target: string; code: string }
  | { phase: "live"; info: ViewerSessionInfo; permissions: Permissions }
  | { phase: "ended"; reason: string };

type FrameSink = (frame: ArrayBuffer) => void;

/** Owns the one remote session of a session window: connect, events, frames, disconnect. */
export function useViewerSession() {
  const backend = useBackend();
  const [state, setState] = useState<ViewerState>({ phase: "connecting", target: "" });
  const [transfers, setTransfers] = useState<Transfer[]>([]);
  const frameSink = useRef<FrameSink | null>(null);
  const sessionId = useRef<string | null>(null);
  const started = useRef(false);

  const handleEvent = useCallback((event: ViewerEvent) => {
    switch (event.kind) {
      case "awaitingApproval":
        setState((current) =>
          current.phase === "connecting"
            ? { phase: "awaiting", target: current.target, code: event.shortAuthCode }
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
        setState({ phase: "ended", reason: event.reason });
        break;
      case "transfer":
        setTransfers((list) => upsertTransfer(list, event.transfer));
        break;
    }
  }, []);

  useEffect(() => {
    // The window's connection request can be used only once.
    if (started.current) return;
    started.current = true;
    const run = async () => {
      const target = (await backend.sessionTarget()) ?? "";
      setState({ phase: "connecting", target });
      try {
        const decodeInCore = !(await canDecodeH264());
        const info = await backend.connect(decodeInCore, handleEvent, (frame) =>
          frameSink.current?.(frame),
        );
        sessionId.current = info.sessionId;
        setState({ phase: "live", info, permissions: info.permissions });
      } catch (error) {
        setState({ phase: "ended", reason: errorMessage(error) });
      }
    };
    void run();
  }, [backend, handleEvent]);

  const disconnect = useCallback(() => {
    const id = sessionId.current;
    sessionId.current = null;
    setState({ phase: "ended", reason: "You ended the session." });
    if (id) void backend.disconnect(id).catch(() => undefined);
  }, [backend]);

  const attachFrames = useCallback((sink: FrameSink | null) => {
    frameSink.current = sink;
  }, []);

  return { state, transfers, disconnect, attachFrames };
}
