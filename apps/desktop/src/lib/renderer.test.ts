import { FRAME_HEADER_BYTES } from "./frames";
import { FrameRenderer } from "./renderer";

const BROKEN = 2;

describe("FrameRenderer", () => {
  it("asks for a keyframe when the core could not decode a frame", () => {
    const canvas = document.createElement("canvas");
    vi.spyOn(canvas, "getContext").mockReturnValue({} as CanvasRenderingContext2D);
    const onResize = vi.fn();
    const onDecodeError = vi.fn();
    const renderer = new FrameRenderer(canvas, onResize, onDecodeError);

    const broken = new Uint8Array(FRAME_HEADER_BYTES);
    broken[0] = BROKEN;
    renderer.push(broken.buffer);

    expect(onDecodeError).toHaveBeenCalledOnce();
    expect(onResize).not.toHaveBeenCalled();
  });
});
