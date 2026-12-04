import { useEffect, useRef, type RefObject } from "react";

import { useBackend } from "../../api";
import type { InputMessage } from "../../api/types";
import { WheelAccumulator, buttonName, toRemotePoint } from "../../lib/pointer";

/**
 * Captures mouse and keyboard on the remote-screen canvas and sends them to the host.
 * Held keys are released when the canvas loses focus, so nothing sticks on the host.
 */
export function useRemoteInput(
  canvasRef: RefObject<HTMLCanvasElement | null>,
  sessionId: string,
  enabled: boolean,
) {
  const backend = useBackend();
  const pressedKeys = useRef(new Set<string>());

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !enabled) return;
    const send = (input: InputMessage) =>
      void backend.sendInput(sessionId, input).catch(() => undefined);
    const wheel = new WheelAccumulator();
    let pendingMove: { x: number; y: number } | null = null;
    let frame = 0;

    const pointAt = (event: MouseEvent) =>
      toRemotePoint(
        event.clientX,
        event.clientY,
        canvas.getBoundingClientRect(),
        canvas.width,
        canvas.height,
      );

    const onMove = (event: PointerEvent) => {
      pendingMove = pointAt(event);
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        if (pendingMove) send({ kind: "move", ...pendingMove });
      });
    };
    const onButton = (pressed: boolean) => (event: PointerEvent) => {
      const button = buttonName(event.button);
      const point = pointAt(event);
      if (!button || !point) return;
      event.preventDefault();
      if (pressed) canvas.focus();
      send({ kind: "move", ...point });
      send({ kind: "button", button, pressed });
    };
    const onWheel = (event: WheelEvent) => {
      event.preventDefault();
      const { dx, dy } = wheel.add(event.deltaX, event.deltaY, event.deltaMode);
      if (dx !== 0 || dy !== 0) send({ kind: "wheel", dx, dy });
    };
    const onKey = (pressed: boolean) => (event: KeyboardEvent) => {
      event.preventDefault();
      if (pressed && event.repeat) return;
      if (pressed) pressedKeys.current.add(event.code);
      else pressedKeys.current.delete(event.code);
      send({ kind: "key", code: event.code, pressed });
    };
    const releaseAll = () => {
      pressedKeys.current.forEach((code) => send({ kind: "key", code, pressed: false }));
      pressedKeys.current.clear();
    };
    const preventMenu = (event: Event) => event.preventDefault();

    const down = onButton(true);
    const up = onButton(false);
    const keyDown = onKey(true);
    const keyUp = onKey(false);
    canvas.addEventListener("pointermove", onMove);
    canvas.addEventListener("pointerdown", down);
    canvas.addEventListener("pointerup", up);
    canvas.addEventListener("wheel", onWheel, { passive: false });
    canvas.addEventListener("keydown", keyDown);
    canvas.addEventListener("keyup", keyUp);
    canvas.addEventListener("blur", releaseAll);
    canvas.addEventListener("contextmenu", preventMenu);
    return () => {
      cancelAnimationFrame(frame);
      releaseAll();
      canvas.removeEventListener("pointermove", onMove);
      canvas.removeEventListener("pointerdown", down);
      canvas.removeEventListener("pointerup", up);
      canvas.removeEventListener("wheel", onWheel);
      canvas.removeEventListener("keydown", keyDown);
      canvas.removeEventListener("keyup", keyUp);
      canvas.removeEventListener("blur", releaseAll);
      canvas.removeEventListener("contextmenu", preventMenu);
    };
  }, [backend, canvasRef, sessionId, enabled]);
}

const CTRL_ALT_DELETE = ["ControlLeft", "AltLeft", "Delete"];

export function sendCtrlAltDelete(send: (input: InputMessage) => void) {
  CTRL_ALT_DELETE.forEach((code) => send({ kind: "key", code, pressed: true }));
  [...CTRL_ALT_DELETE].reverse().forEach((code) => send({ kind: "key", code, pressed: false }));
}
