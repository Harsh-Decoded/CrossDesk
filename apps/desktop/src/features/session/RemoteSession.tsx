import { useEffect, useRef, useState } from "react";

import { useBackend } from "../../api";
import type { Permissions, Quality, Transfer, ViewerSessionInfo } from "../../api/types";
import { errorMessage, formatBytes, platformName } from "../../lib/format";
import { FrameRenderer } from "../../lib/renderer";
import { sendCtrlAltDelete, useRemoteInput } from "./useRemoteInput";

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
  const stageRef = useRef<HTMLDivElement>(null);
  const [hasPicture, setHasPicture] = useState(false);
  const [clipboardSync, setClipboardSync] = useState(true);
  const id = info.sessionId;

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const renderer = new FrameRenderer(
      canvas,
      () => setHasPicture(true),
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

  const sendFile = async () => {
    const path = await backend.pickFile();
    if (!path) return;
    try {
      await backend.sendFileToHost(id, path);
    } catch (error) {
      onMessage(errorMessage(error));
    }
  };

  const toggleFullscreen = () => {
    if (document.fullscreenElement) void document.exitFullscreen();
    else void stageRef.current?.requestFullscreen();
  };

  return (
    <div className="session" role="application" aria-label={`Remote screen of ${info.host.name}`}>
      <header className="session__bar">
        <p className="session__host">
          {info.host.name}
          <small>
            {platformName(info.host.platform)}, code {info.shortAuthCode}
          </small>
        </p>
        {info.monitors.length > 1 && (
          <label>
            <span className="visually-hidden">Screen</span>
            <select onChange={(e) => void backend.selectMonitor(id, Number(e.target.value))}>
              {info.monitors.map((monitor) => (
                <option key={monitor.id} value={monitor.id}>
                  {monitor.name} ({monitor.width}×{monitor.height})
                </option>
              ))}
            </select>
          </label>
        )}
        <label>
          <span className="visually-hidden">Picture quality</span>
          <select
            defaultValue="balanced"
            onChange={(e) => void backend.setQuality(id, e.target.value as Quality)}
          >
            <option value="smooth">Smooth motion</option>
            <option value="balanced">Balanced</option>
            <option value="sharp">Sharp text</option>
          </select>
        </label>
        {permissions.clipboard && (
          <button
            type="button"
            className="button"
            aria-pressed={clipboardSync}
            onClick={() => {
              const next = !clipboardSync;
              setClipboardSync(next);
              void backend.setClipboardSync(id, next);
            }}
          >
            {clipboardSync ? "Clipboard shared" : "Clipboard off"}
          </button>
        )}
        {permissions.controlInput && (
          <button
            type="button"
            className="button"
            onClick={() =>
              sendCtrlAltDelete((input) => void backend.sendInput(id, input).catch(() => undefined))
            }
          >
            Ctrl+Alt+Del
          </button>
        )}
        {permissions.fileTransfer && (
          <button type="button" className="button" onClick={() => void sendFile()}>
            Send a file
          </button>
        )}
        <button type="button" className="button" onClick={toggleFullscreen}>
          Full screen
        </button>
        <button type="button" className="button button--danger" onClick={onDisconnect}>
          Disconnect
        </button>
      </header>

      <div className="session__stage" ref={stageRef}>
        <canvas
          ref={canvasRef}
          className="session__canvas"
          tabIndex={0}
          aria-label="Remote screen. Click to control; keys go to the remote computer while this has focus."
        />
        {!hasPicture && (
          <div className="session__overlay">
            <p>Waiting for the first picture from {info.host.name}…</p>
          </div>
        )}
        {transfers.length > 0 && <TransferList transfers={transfers} />}
      </div>

      <footer className="session__status">
        <span>
          {permissions.controlInput
            ? "Click the screen to take control. Keys go to the remote computer while it has focus."
            : "View only. The other person has not allowed control."}
        </span>
      </footer>
    </div>
  );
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
