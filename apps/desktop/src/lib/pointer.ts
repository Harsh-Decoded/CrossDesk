import type { MouseButtonName } from "../api/types";

export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

/**
 * Converts a pointer position inside an element that shows the remote screen
 * with `object-fit: contain` into 0..1 coordinates on the remote screen.
 * Returns null when the pointer is over the letterbox bars.
 */
export function toRemotePoint(
  clientX: number,
  clientY: number,
  element: Box,
  screenWidth: number,
  screenHeight: number,
): { x: number; y: number } | null {
  if (element.width <= 0 || element.height <= 0 || screenWidth <= 0 || screenHeight <= 0) {
    return null;
  }
  const scale = Math.min(element.width / screenWidth, element.height / screenHeight);
  const shownWidth = screenWidth * scale;
  const shownHeight = screenHeight * scale;
  const offsetX = element.left + (element.width - shownWidth) / 2;
  const offsetY = element.top + (element.height - shownHeight) / 2;
  const x = (clientX - offsetX) / shownWidth;
  const y = (clientY - offsetY) / shownHeight;
  if (x < 0 || x > 1 || y < 0 || y > 1) return null;
  return { x, y };
}

const BUTTONS: Record<number, MouseButtonName> = {
  0: "left",
  1: "middle",
  2: "right",
  3: "back",
  4: "forward",
};

export function buttonName(button: number): MouseButtonName | null {
  return BUTTONS[button] ?? null;
}

const PIXELS_PER_LINE = 40;

/**
 * Turns wheel deltas into whole scroll lines, keeping the remainder so smooth
 * touchpads still scroll. Positive = down/right, like the protocol.
 */
export class WheelAccumulator {
  private x = 0;
  private y = 0;

  add(deltaX: number, deltaY: number, deltaMode: number): { dx: number; dy: number } {
    const perLine = deltaMode === 1 ? 1 : deltaMode === 2 ? 1 / 10 : PIXELS_PER_LINE;
    this.x += deltaX / perLine;
    this.y += deltaY / perLine;
    const dx = Math.trunc(this.x);
    const dy = Math.trunc(this.y);
    this.x -= dx;
    this.y -= dy;
    return { dx, dy };
  }
}
