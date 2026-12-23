import { useEffect, useRef, useState } from "react";

import { useBackend } from "../../api";
import { currentWindow } from "../../api/appWindow";
import type { FileRow, Rights, StartedSession } from "../../api/types";
import { WindowButtons } from "../../components/WindowButtons";
import { FrameRenderer } from "../../lib/renderer";
import { FloatingBar } from "./FloatingBar";
import { OtherDevice } from "./OtherDevice";
import { SessionFiles } from "./SessionFiles";
import { Toolbar } from "./Toolbar";
import { useRemoteInput } from "./useRemoteInput";
import { useTools } from "./useTools";

interface LiveSessionProps {
  session: StartedSession;
  rights: Rights;
  files: FileRow[];
  onCloseFile: (id: string) => void;
  showPictures: (sink: ((picture: ArrayBuffer) => void) | null) => void;
  onDisconnect: () => void;
}

interface Size {
  width: number;
  height: number;
}

export function LiveSession(props: LiveSessionProps) {
  const { session, rights, files, onCloseFile, showPictures, onDisconnect } = props;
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

  const focusScreen = () => canvasRef.current?.focus();
  // At the start, and when full screen moves the tools: the one with the focus is gone then.
  useEffect(focusScreen, [isFull]);
  const closeFile = (id: string) => {
    onCloseFile(id);
    focusScreen();
  };

  const name = <OtherDevice name={session.name} platform={session.platform} code={session.code} />;
  const toolbar = (
    <Toolbar session={session} rights={rights} tools={tools} onDisconnect={onDisconnect} />
  );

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
            tabIndex={0}
            aria-label={`The screen of ${session.name}. Keys go there while it has the focus.`}
          />
        </div>
        {!size && (
          <p className="stage__waiting" role="status">
            Waiting for the first picture
          </p>
        )}
        <SessionFiles files={files} problem={tools.fileProblem} onClose={closeFile} />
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
