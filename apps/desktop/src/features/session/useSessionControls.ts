import { useCallback, useState } from "react";

import { useBackend } from "../../api";
import { currentWindow } from "../../api/appWindow";
import type { Quality, ViewerSessionInfo } from "../../api/types";
import { errorMessage } from "../../lib/format";
import { pressCombo } from "../../lib/keyCombos";

export type Scale = "fit" | "actual";

/** State and actions behind the session toolbar. */
export function useSessionControls(info: ViewerSessionInfo, onMessage: (text: string) => void) {
  const backend = useBackend();
  const id = info.sessionId;
  const firstMonitor = info.monitors.find((m) => m.primary) ?? info.monitors[0];
  const [quality, setQualityState] = useState<Quality>("balanced");
  const [monitorId, setMonitorId] = useState(firstMonitor?.id ?? 0);
  const [clipboardSync, setClipboardSyncState] = useState(true);
  const [scale, setScale] = useState<Scale>("fit");
  const [fullscreen, setFullscreenState] = useState(false);

  const setQuality = (next: Quality) => {
    setQualityState(next);
    void backend.setQuality(id, next);
  };

  const selectMonitor = (next: number) => {
    setMonitorId(next);
    void backend.selectMonitor(id, next);
  };

  const toggleClipboard = () => {
    const next = !clipboardSync;
    setClipboardSyncState(next);
    void backend.setClipboardSync(id, next);
  };

  const setFullscreen = useCallback((on: boolean) => {
    setFullscreenState(on);
    void currentWindow().setFullscreen(on);
  }, []);

  const sendKeys = (codes: string[]) =>
    pressCombo(codes, (input) => void backend.sendInput(id, input).catch(() => undefined));

  const sendFile = async () => {
    const path = await backend.pickFile();
    if (!path) return;
    try {
      await backend.sendFileToHost(id, path);
    } catch (error) {
      onMessage(errorMessage(error));
    }
  };

  return {
    quality,
    setQuality,
    monitorId,
    selectMonitor,
    clipboardSync,
    toggleClipboard,
    scale,
    setScale,
    fullscreen,
    setFullscreen,
    sendKeys,
    sendFile: () => void sendFile(),
  };
}

export type SessionControls = ReturnType<typeof useSessionControls>;
