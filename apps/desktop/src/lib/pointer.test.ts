import { WheelAccumulator, toNearestRemotePoint, toRemotePoint } from "./pointer";

const box = { left: 0, top: 0, width: 400, height: 300 };

describe("toRemotePoint", () => {
  it("maps corners of a letterboxed picture", () => {
    // 16:9 picture inside 4:3 box: bars above and below, picture height 225.
    expect(toRemotePoint(0, 37.5, box, 1920, 1080)).toEqual({ x: 0, y: 0 });
    expect(toRemotePoint(400, 262.5, box, 1920, 1080)).toEqual({ x: 1, y: 1 });
  });

  it("returns null over the bars or with no picture", () => {
    expect(toRemotePoint(200, 10, box, 1920, 1080)).toBeNull();
    expect(toRemotePoint(10, 10, box, 0, 0)).toBeNull();
  });
});

describe("toNearestRemotePoint", () => {
  it("stays on the edge of the picture for a pointer beside it", () => {
    expect(toNearestRemotePoint(200, 10, box, 1920, 1080)).toEqual({ x: 0.5, y: 0 });
    expect(toNearestRemotePoint(-50, 900, box, 1920, 1080)).toEqual({ x: 0, y: 1 });
  });

  it("returns null with no picture", () => {
    expect(toNearestRemotePoint(10, 10, box, 0, 0)).toBeNull();
  });
});

describe("WheelAccumulator", () => {
  it("collects small pixel deltas into whole lines", () => {
    const wheel = new WheelAccumulator();
    expect(wheel.add(0, 20, 0)).toEqual({ dx: 0, dy: 0 });
    expect(wheel.add(0, 20, 0)).toEqual({ dx: 0, dy: 1 });
    expect(wheel.add(0, -3, 1)).toEqual({ dx: 0, dy: -3 });
  });
});
