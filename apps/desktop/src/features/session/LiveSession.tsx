import { useEffect, useRef, useState } from "react";

import { useBackend } from "../../api";
import { currentWindow } from "../../api/appWindow";
import type { FileRow, Rights, StartedSession } from "../../api/types";
import { Button } from "../../components/Button";
import { WindowButtons } from "../../components/WindowButtons";
import { FrameRenderer } from "../../lib/renderer";
import { FloatingBar } from "./FloatingBar";
import { OtherDevice } from "./OtherDevice";
import { SessionFiles } from "./SessionFiles";
import { Toolbar } from "./Toolbar";
import { useRemoteInput } from "./useRemoteInput";
import { useScreenFocus } from "./useScreenFocus";
import { useTools } from "./useTools";

interface LiveSessionProps {
  session: StartedSession;
  rights: Rights;
  /** Why nothing of the other device is heard. */
  noSound: string | null;
  /** See `useScreenFocus`. */
  startsWithoutKeys: boolean;
  files: FileRow[];
  onCloseFile: (id: string) => void;
  showPictures: (sink: ((picture: ArrayBuffer) => void) | null) => void;
}

interface Size {
  width: number;
  height: number;
}

export function LiveSession(props: LiveSessionProps) {
  const { session, rights, noSound, startsWithoutKeys, files, onCloseFile, showPictures } = props;
  const backend = useBackend();
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [size, setSize] = useState<Size | null>(null);
  const tools = useTools(session);
  const { isFull } = tools;

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const askAgain = () => void backend.requestKeyframe().catch(() => undefined);
    const renderer = new FrameRenderer(
      canvas,
      (width, height) => setSize({ width, height }),
      askAgain,
    );
    showPictures((picture) => renderer.push(picture));
    // What arrived before this page was ready is lost.
    askAgain();
    return () => {
      showPictures(null);
      renderer.close();
    };
  }, [backend, showPictures]);

  // The end of a session is a message in a normal window.
  useEffect(() => () => void currentWindow().setFullscreen(false), []);

  useRemoteInput(canvasRef, rights.control);
  const focus = useScreenFocus(canvasRef, startsWithoutKeys);

  const name = <OtherDevice name={session.name} platform={session.platform} code={session.code} />;
  const toolbar = <Toolbar session={session} rights={rights} noSound={noSound} tools={tools} />;

  return (
    <div className="window">
      {!isFull && (
        <header className="title-bar" data-tauri-drag-region>
          <div className="title-bar__tools" data-tauri-drag-region>
            {name}
            {toolbar}
          </div>
          <WindowButtons />
        </header>
      )}
      <main className="stage">
        {isFull && (
          <FloatingBar isPinned={tools.isPinned}>
            {name}
            {toolbar}
          </FloatingBar>
        )}
        <div className={tools.size === "fit" ? "stage__fit" : "stage__original"}>
          <canvas
            ref={canvasRef}
            className="remote-screen"
            style={tools.size === "original" ? originalSize(size) : undefined}
            // The Tab key can still belong to the password.
            tabIndex={focus.waitsForClick ? -1 : 0}
            onFocus={focus.onScreenFocused}
            aria-label={`The screen of ${session.name}. Keys go there while it has the focus.`}
          />
        </div>
        {!size && (
          <p className="stage__waiting" role="status">
            Waiting for the first picture
          </p>
        )}
        {focus.waitsForClick && rights.control && (
          <div role="status" className="stage__hint">
            <Button kind="frame" onClick={focus.focusScreen}>
              Click the picture to type there
            </Button>
          </div>
        )}
        <SessionFiles
          files={files}
          onClose={onCloseFile}
          problem={tools.fileProblem}
          onCloseProblem={tools.closeFileProblem}
        />
      </main>
    </div>
  );
}

/** One pixel there is one pixel here, also on a display that enlarges everything. */
function originalSize(size: Size | null) {
  if (!size) return undefined;
  const ratio = window.devicePixelRatio || 1;
  return { width: size.width / ratio, height: size.height / ratio };
}
