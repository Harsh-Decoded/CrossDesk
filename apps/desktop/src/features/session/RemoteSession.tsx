import { useEffect, useRef, useState } from "react";

import { useBackend } from "../../api";
import type { Permissions, Transfer, ViewerSessionInfo } from "../../api/types";
import { TitleBar } from "../../components/TitleBar";
import { formatBytes, platformName } from "../../lib/format";
import { FrameRenderer } from "../../lib/renderer";
import { FloatingBar } from "./FloatingBar";
import { SessionToolbar } from "./SessionToolbar";
import { useRemoteInput } from "./useRemoteInput";
import { useSessionControls } from "./useSessionControls";

interface RemoteSessionProps {
  info: ViewerSessionInfo;
  permissions: Permissions;
  transfers: Transfer[];
  attachFrames: (sink: ((frame: ArrayBuffer) => void) | null) => void;
  onDisconnect: () => void;
  onMessage: (message: string) => void;
}

export function RemoteSession({
  info,
  permissions,
  transfers,
  attachFrames,
  onDisconnect,
  onMessage,
}: RemoteSessionProps) {
  const backend = useBackend();
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [picture, setPicture] = useState<{ width: number; height: number } | null>(null);
  const [pinned, setPinned] = useState(false);
  const controls = useSessionControls(info, onMessage);
  const id = info.sessionId;

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const renderer = new FrameRenderer(
      canvas,
      (width, height) => setPicture({ width, height }),
      () => void backend.requestKeyframe(id),
    );
    attachFrames((frame) => renderer.push(frame));
    void backend.requestKeyframe(id);
    canvas.focus();
    return () => {
      attachFrames(null);
      renderer.close();
    };
  }, [attachFrames, backend, id]);

  useRemoteInput(canvasRef, id, permissions.controlInput);

  const toolbar = (
    <SessionToolbar
      info={info}
      permissions={permissions}
      controls={controls}
      onDisconnect={onDisconnect}
      pin={controls.fullscreen ? { pinned, toggle: () => setPinned(!pinned) } : undefined}
    />
  );
  const title = (
    <>
      {info.host.name}
      <small>
        {platformName(info.host.platform)} · code {info.shortAuthCode}
      </small>
    </>
  );

  return (
    <div className="session" role="application" aria-label={`Remote screen of ${info.host.name}`}>
      {!controls.fullscreen && <TitleBar title={title}>{toolbar}</TitleBar>}
      <div className={`session__stage session__stage--${controls.scale}`}>
        <canvas
          ref={canvasRef}
          className="session__canvas"
          style={controls.scale === "actual" ? actualSize(picture) : undefined}
          tabIndex={0}
          aria-label="Remote screen. Click to control; keys go to the remote computer while this has focus."
        />
        {!picture && (
          <div className="session__overlay">
            <p>Waiting for the first picture from {info.host.name}…</p>
          </div>
        )}
        {transfers.length > 0 && <TransferList transfers={transfers} />}
      </div>
      {controls.fullscreen && <FloatingBar pinned={pinned}>{toolbar}</FloatingBar>}
    </div>
  );
}

/** One remote pixel per screen pixel, also on scaled (high-DPI) displays. */
function actualSize(picture: { width: number; height: number } | null) {
  if (!picture) return undefined;
  const ratio = window.devicePixelRatio || 1;
  return { width: picture.width / ratio, height: picture.height / ratio };
}

export function TransferList({ transfers }: { transfers: Transfer[] }) {
  return (
    <ul className="transfers" aria-label="File transfers">
      {transfers.map((transfer) => (
        <li key={transfer.transferId} className="transfer">
          <strong>{transfer.fileName}</strong>
          {transfer.state === "inProgress" && (
            <>
              <progress value={transfer.bytesDone} max={Math.max(transfer.bytesTotal, 1)} />
              <span>
                {formatBytes(transfer.bytesDone)} of {formatBytes(transfer.bytesTotal)}
              </span>
            </>
          )}
          {transfer.state === "completed" && (
            <span>
              {transfer.direction === "download"
                ? `Saved to ${transfer.detail ?? "Downloads"}`
                : "Sent"}
            </span>
          )}
          {transfer.state === "failed" && <span>Failed: {transfer.detail}</span>}
        </li>
      ))}
    </ul>
  );
}
