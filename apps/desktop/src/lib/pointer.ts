import type { MouseButtonName } from "../api/types";

export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface Point {
  x: number;
  y: number;
}

/**
 * Converts a pointer position inside an element that shows the remote screen
 * with `object-fit: contain` into 0..1 coordinates on the remote screen.
 * Returns null when the pointer is not over the picture, for example over the letterbox bars.
 */
export function toRemotePoint(
  clientX: number,
  clientY: number,
  element: Box,
  screenWidth: number,
  screenHeight: number,
): Point | null {
  const point = toScreenOrBeyond(clientX, clientY, element, screenWidth, screenHeight);
  const isInside = point && isInRange(point.x) && isInRange(point.y);
  return isInside ? point : null;
}

/** Like `toRemotePoint`, but beside the picture it gives the nearest point of its edge. */
export function toNearestRemotePoint(
  clientX: number,
  clientY: number,
  element: Box,
  screenWidth: number,
  screenHeight: number,
): Point | null {
  const point = toScreenOrBeyond(clientX, clientY, element, screenWidth, screenHeight);
  return point && { x: intoRange(point.x), y: intoRange(point.y) };
}

const isInRange = (value: number) => value >= 0 && value <= 1;
const intoRange = (value: number) => Math.min(Math.max(value, 0), 1);

function toScreenOrBeyond(
  clientX: number,
  clientY: number,
  element: Box,
  screenWidth: number,
  screenHeight: number,
): Point | null {
  if (element.width <= 0 || element.height <= 0 || screenWidth <= 0 || screenHeight <= 0) {
    return null;
  }
  const scale = Math.min(element.width / screenWidth, element.height / screenHeight);
  const shownWidth = screenWidth * scale;
  const shownHeight = screenHeight * scale;
  const offsetX = element.left + (element.width - shownWidth) / 2;
  const offsetY = element.top + (element.height - shownHeight) / 2;
  return { x: (clientX - offsetX) / shownWidth, y: (clientY - offsetY) / shownHeight };
}

interface MouseButton {
  name: MouseButtonName;
  /** What `MouseEvent.button` says when this button changes. */
  number: number;
  /** The bit in `MouseEvent.buttons` while it is down. */
  bit: number;
}

export const MOUSE_BUTTONS: MouseButton[] = [
  { name: "left", number: 0, bit: 1 },
  { name: "middle", number: 1, bit: 4 },
  { name: "right", number: 2, bit: 2 },
  { name: "back", number: 3, bit: 8 },
  { name: "forward", number: 4, bit: 16 },
];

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
