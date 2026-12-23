import { fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { SampleOptions } from "../../api/sampleBackend";
import { renderPage } from "../../test/renderPage";
import { SessionWindow } from "./SessionWindow";

const open = (options?: SampleOptions) => renderPage(<SessionWindow />, options);
const remoteScreen = () => screen.getByLabelText(/^The screen of/);

type Page = Awaited<ReturnType<typeof open>>;

/** What was sent to the other computer, as short words: "left down", "KeyA up", "to 0.5 1". */
function sent({ backend }: Page): string[] {
  return backend.sendInput.mock.calls.map(([input]) => {
    if (input.kind === "move") return `to ${input.x} ${input.y}`;
    if (input.kind === "wheel") return `wheel ${input.dx} ${input.dy}`;
    const name = input.kind === "button" ? input.button : input.code;
    return `${name} ${input.pressed ? "down" : "up"}`;
  });
}

const buttonsSent = (page: Page) => sent(page).filter((word) => /^(left|right) /.test(word));

const LEFT = 1;
const RIGHT = 2;

describe("the mouse", () => {
  // The picture is 300 x 150 and fills this box.
  const box = new DOMRect(0, 100, 600, 300);
  const middle = { clientX: 300, clientY: 250 };
  const aboveThePicture = { clientX: 300, clientY: 20 };

  beforeEach(() => {
    vi.spyOn(HTMLCanvasElement.prototype, "getBoundingClientRect").mockReturnValue(box);
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((draw) => {
      draw(0);
      return 0;
    });
  });
  afterEach(() => vi.restoreAllMocks());

  const press = (where: object) =>
    fireEvent.pointerDown(remoteScreen(), { button: 0, buttons: LEFT, ...where });
  const letGo = (where: object) =>
    fireEvent.pointerUp(remoteScreen(), { button: 0, buttons: 0, ...where });

  it("presses and lets go where it points", async () => {
    const page = await open();
    press(middle);
    letGo(middle);
    expect(sent(page)).toEqual(["to 0.5 0.5", "left down", "to 0.5 0.5", "left up"]);
  });

  it("a button that is let go outside the picture is let go there too", async () => {
    const page = await open();
    const capture = vi.spyOn(HTMLElement.prototype, "setPointerCapture");
    press(middle);
    expect(capture).toHaveBeenCalledOnce();
    fireEvent.pointerMove(remoteScreen(), { button: -1, buttons: LEFT, ...aboveThePicture });
    letGo(aboveThePicture);
    expect(sent(page)).toEqual(["to 0.5 0.5", "left down", "to 0.5 0", "to 0.5 0", "left up"]);
  });

  it("a second button counts, although the browser tells it as a move", async () => {
    const page = await open();
    press(middle);
    fireEvent.pointerMove(remoteScreen(), { button: 2, buttons: LEFT | RIGHT, ...middle });
    fireEvent.pointerMove(remoteScreen(), { button: 0, buttons: RIGHT, ...middle });
    fireEvent.pointerUp(remoteScreen(), { button: 2, buttons: 0, ...middle });
    expect(buttonsSent(page)).toEqual(["left down", "right down", "left up", "right up"]);
  });

  it("notices later that a button was let go where nobody told it", async () => {
    const page = await open();
    press(middle);
    fireEvent.pointerMove(remoteScreen(), { button: -1, buttons: 0, ...middle });
    expect(sent(page)).toContain("left up");
  });

  it("a button that went down somewhere else does nothing there", async () => {
    const page = await open();
    fireEvent.pointerMove(remoteScreen(), { button: -1, buttons: LEFT, ...middle });
    press(aboveThePicture);
    letGo(middle);
    expect(buttonsSent(page)).toEqual([]);
  });

  it("lets go when the browser takes the pointer away, and when the focus leaves", async () => {
    const page = await open();
    press(middle);
    fireEvent.pointerCancel(remoteScreen(), { button: 0, buttons: 0 });
    expect(sent(page).at(-1)).toBe("left up");
    press(middle);
    fireEvent.blur(remoteScreen());
    expect(sent(page).at(-1)).toBe("left up");
    letGo(middle);
    expect(buttonsSent(page)).toEqual(["left down", "left up", "left down", "left up"]);
  });

  it("lets go when it may only watch from now on", async () => {
    const page = await open();
    press(middle);
    await page.tell({
      kind: "rights",
      value: { hear: false, control: false, clipboard: false, files: false },
    });
    expect(sent(page).at(-1)).toBe("left up");
  });
});

describe("the keyboard", () => {
  const down = (code: string, key: string) => fireEvent.keyDown(remoteScreen(), { code, key });
  const up = (code: string, key: string) => fireEvent.keyUp(remoteScreen(), { code, key });

  /** Windows presses the left Ctrl key itself, just before the right Alt key. */
  const pressAltGrQ = () => {
    down("ControlLeft", "Control");
    down("AltRight", "AltGraph");
    down("KeyQ", "@");
    up("KeyQ", "@");
    up("ControlLeft", "Control");
    up("AltRight", "AltGraph");
  };

  it("AltGr of Windows arrives as AltGr alone", async () => {
    const page = await open({ platform: "windows" });
    pressAltGrQ();
    expect(sent(page)).toEqual([
      "ControlLeft down",
      "ControlLeft up",
      "AltRight down",
      "KeyQ down",
      "KeyQ up",
      "AltRight up",
    ]);
  });

  it("Ctrl and Alt stay together on Windows, also with the right Alt key without AltGr", async () => {
    const page = await open({ platform: "windows" });
    for (const alt of ["AltLeft", "AltRight"]) {
      down("ControlLeft", "Control");
      down(alt, "Alt");
      down("Delete", "Delete");
    }
    expect(sent(page)).toEqual([
      "ControlLeft down",
      "AltLeft down",
      "Delete down",
      "ControlLeft down",
      "AltRight down",
      "Delete down",
    ]);
  });

  it("Ctrl and AltGr stay together on Linux, where each is a key of its own", async () => {
    const page = await open({ platform: "linux" });
    pressAltGrQ();
    expect(sent(page)).toEqual([
      "ControlLeft down",
      "AltRight down",
      "KeyQ down",
      "KeyQ up",
      "ControlLeft up",
      "AltRight up",
    ]);
  });

  it.each([
    ["AudioVolumeMute", "AudioVolumeMute"],
    ["AudioVolumeDown", "AudioVolumeDown"],
    ["AudioVolumeUp", "AudioVolumeUp"],
    ["VolumeMute", "VolumeMute"],
    ["VolumeDown", "VolumeDown"],
    ["VolumeUp", "VolumeUp"],
    ["", "AudioVolumeUp"],
  ])("the volume keys change this computer, not the other one (“%s”, “%s”)", async (code, key) => {
    const page = await open();
    const wasLeftToTheBrowser = [down(code, key), up(code, key)];
    expect(wasLeftToTheBrowser).toEqual([true, true]);
    expect(sent(page)).toEqual([]);
  });

  it("a key that is held stays down there while the volume changes here", async () => {
    const page = await open();
    const wasLeftToTheBrowser = down("ShiftLeft", "Shift");
    expect(wasLeftToTheBrowser).toBe(false);
    down("AudioVolumeUp", "AudioVolumeUp");
    up("AudioVolumeUp", "AudioVolumeUp");
    expect(sent(page)).toEqual(["ShiftLeft down"]);
    up("ShiftLeft", "Shift");
    expect(sent(page)).toEqual(["ShiftLeft down", "ShiftLeft up"]);
  });

  it("a key that went down somewhere else is not let go there", async () => {
    const page = await open();
    up("Enter", "Enter");
    expect(sent(page)).toEqual([]);
  });
});
