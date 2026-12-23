import { useEffect, type RefObject } from "react";

import { useBackend } from "../../api";
import type { PageInput } from "../../api/types";
import { useStart } from "../../look";
import { RemoteKeyboard } from "./remoteKeyboard";
import { RemoteMouse } from "./remoteMouse";

/**
 * Captures mouse and keyboard on the remote-screen canvas and sends them to the host.
 * Held keys and buttons are released when the canvas loses the focus, so nothing sticks there.
 */
export function useRemoteInput(canvasRef: RefObject<HTMLCanvasElement | null>, enabled: boolean) {
  const backend = useBackend();
  const { platform } = useStart();

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !enabled) return;
    const send = (input: PageInput) => void backend.sendInput(input).catch(() => undefined);
    const mouse = new RemoteMouse(canvas, send);
    const keyboard = new RemoteKeyboard(platform, send);
    const releaseAll = () => {
      mouse.releaseAll();
      keyboard.releaseAll();
    };

    const listening = new AbortController();
    const { signal } = listening;
    canvas.addEventListener("pointermove", mouse.onPointer, { signal });
    canvas.addEventListener("pointerdown", mouse.onPointer, { signal });
    canvas.addEventListener("pointerup", mouse.onPointer, { signal });
    canvas.addEventListener("pointercancel", mouse.releaseAll, { signal });
    canvas.addEventListener("wheel", mouse.onWheel, { signal, passive: false });
    canvas.addEventListener("keydown", keyboard.onKeyDown, { signal });
    canvas.addEventListener("keyup", keyboard.onKeyUp, { signal });
    canvas.addEventListener("blur", releaseAll, { signal });
    canvas.addEventListener("contextmenu", (event) => event.preventDefault(), { signal });
    return () => {
      listening.abort();
      releaseAll();
    };
  }, [backend, canvasRef, enabled, platform]);
}
