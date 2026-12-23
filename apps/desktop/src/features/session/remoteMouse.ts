import type { MouseButtonName, PageInput } from "../../api/types";
import {
  MOUSE_BUTTONS,
  WheelAccumulator,
  toNearestRemotePoint,
  toRemotePoint,
  type Point,
} from "../../lib/pointer";

/** The mouse above the picture of the other screen, and the buttons that are down there. */
export class RemoteMouse {
  private readonly held = new Set<MouseButtonName>();
  private readonly wheel = new WheelAccumulator();
  private nextMove: Point | null = null;
  private frame = 0;

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly send: (input: PageInput) => void,
  ) {}

  /**
   * For every pointer event. While one button is down, the browser tells about the others only as
   * moves, so each event is compared with the buttons that are down there.
   */
  onPointer = (event: PointerEvent) => {
    let hasChanged = false;
    for (const { name, number, bit } of MOUSE_BUTTONS) {
      const isDown = (event.buttons & bit) !== 0;
      if (this.held.has(name) && !isDown) {
        this.letGo(name, event);
        hasChanged = true;
      }
      if (!this.held.has(name) && isDown && event.button === number) {
        this.press(name, event);
        hasChanged = true;
      }
    }
    if (!hasChanged) this.moveSoon(event);
  };

  onWheel = (event: WheelEvent) => {
    event.preventDefault();
    const { dx, dy } = this.wheel.add(event.deltaX, event.deltaY, event.deltaMode);
    if (dx !== 0 || dy !== 0) this.send({ kind: "wheel", dx, dy });
  };

  releaseAll = () => {
    this.forgetMove();
    this.held.forEach((button) => this.send({ kind: "button", button, pressed: false }));
    this.held.clear();
  };

  private press(button: MouseButtonName, event: PointerEvent) {
    const point = this.pointAt(event, toRemotePoint);
    if (!point) return;
    event.preventDefault();
    this.canvas.focus();
    // From now on every event comes here, also from beside the picture and outside the window.
    this.canvas.setPointerCapture(event.pointerId);
    this.held.add(button);
    this.moveNow(point);
    this.send({ kind: "button", button, pressed: true });
  }

  private letGo(button: MouseButtonName, event: PointerEvent) {
    event.preventDefault();
    this.held.delete(button);
    const point = this.pointAt(event, toNearestRemotePoint);
    if (point) this.moveNow(point);
    this.send({ kind: "button", button, pressed: false });
  }

  /** Many moves come between two pictures. Only the last one of them is sent. */
  private moveSoon(event: PointerEvent) {
    const isDragging = this.held.size > 0;
    this.nextMove = this.pointAt(event, isDragging ? toNearestRemotePoint : toRemotePoint);
    if (this.frame) return;
    this.frame = requestAnimationFrame(() => {
      this.frame = 0;
      if (this.nextMove) this.send({ kind: "move", ...this.nextMove });
    });
  }

  private moveNow(point: Point) {
    this.forgetMove();
    this.send({ kind: "move", ...point });
  }

  private forgetMove() {
    cancelAnimationFrame(this.frame);
    this.frame = 0;
  }

  private pointAt(event: PointerEvent, convert: typeof toRemotePoint) {
    const { canvas } = this;
    const box = canvas.getBoundingClientRect();
    return convert(event.clientX, event.clientY, box, canvas.width, canvas.height);
  }
}
