import { useState } from "react";

import { useBackend } from "../../api";
import { currentWindow } from "../../api/appWindow";
import type { Quality, StartedSession } from "../../api/types";
import { useAction } from "../../lib/useAction";

export type ScreenSize = "fit" | "original";

const ignore = () => undefined;

/** What the tools of a session are set to, and what they do. */
export function useTools(session: StartedSession) {
  const backend = useBackend();
  const [size, setSize] = useState<ScreenSize>("fit");
  const [quality, setQuality] = useState<Quality>("balanced");
  const [screenId, setScreenId] = useState(session.firstScreen);
  const [showsPointer, setShowsPointer] = useState(session.showsPointer);
  const [hearsSound, setHearsSound] = useState(true);
  const [sharesClipboard, setSharesClipboard] = useState(true);
  const [isFull, setIsFull] = useState(false);
  const [isPinned, setIsPinned] = useState(false);
  const files = useAction();

  const sendFile = async () => {
    const path = await backend.pickFile();
    if (!path) return;
    // Not awaited: it ends when the file is there, and the next one can be chosen before that.
    void files.run(() => backend.sendFileToDevice(path), path);
  };

  return {
    size,
    setSize,
    quality,
    pickQuality: (next: Quality) => {
      setQuality(next);
      void backend.setQuality(next).catch(ignore);
    },
    screenId,
    pickScreen: (next: number) => {
      setScreenId(next);
      void backend.selectScreen(next).catch(ignore);
    },
    showsPointer,
    showPointer: (shown: boolean) => {
      setShowsPointer(shown);
      void backend.showPointer(shown).catch(ignore);
    },
    hearsSound,
    flipSound: () => {
      setHearsSound(!hearsSound);
      void backend.hearSound(!hearsSound).catch(ignore);
    },
    sharesClipboard,
    flipClipboard: () => {
      setSharesClipboard(!sharesClipboard);
      void backend.shareClipboard(!sharesClipboard).catch(ignore);
    },
    isFull,
    showFull: (full: boolean) => {
      setIsFull(full);
      void currentWindow().setFullscreen(full);
    },
    isPinned,
    flipPin: () => setIsPinned(!isPinned),
    pressKeys: (codes: number[]) => void backend.pressKeys(codes).catch(ignore),
    sendFile: () => void files.run(sendFile),
    disconnect: () => void backend.disconnect().catch(ignore),
    fileProblem: files.problem,
    closeFileProblem: files.clearProblem,
  };
}

export type Tools = ReturnType<typeof useTools>;
