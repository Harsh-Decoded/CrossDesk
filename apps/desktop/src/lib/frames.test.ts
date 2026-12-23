import { FRAME_HEADER_BYTES, codecFromAnnexB, parseFrame } from "./frames";

function message(kind: number, width: number, height: number, payload: number[]) {
  const buffer = new ArrayBuffer(FRAME_HEADER_BYTES + payload.length);
  const view = new DataView(buffer);
  view.setUint8(0, kind);
  view.setUint8(1, 1);
  view.setUint32(4, width, true);
  view.setUint32(8, height, true);
  view.setBigUint64(12, 99n, true);
  new Uint8Array(buffer, FRAME_HEADER_BYTES).set(payload);
  return buffer;
}

describe("parseFrame", () => {
  it("reads the header and payload", () => {
    const frame = parseFrame(message(0, 1920, 1080, [0, 0, 1, 0x65]));
    expect(frame).toMatchObject({
      kind: "h264",
      keyframe: true,
      width: 1920,
      height: 1080,
      timestampUs: 99,
    });
    expect(Array.from(frame?.payload ?? [])).toEqual([0, 0, 1, 0x65]);
  });

  it("rejects short buffers, unknown kinds and wrong RGBA sizes", () => {
    expect(parseFrame(new ArrayBuffer(4))).toBeNull();
    expect(parseFrame(message(7, 1, 1, []))).toBeNull();
    expect(parseFrame(message(1, 2, 2, [1, 2, 3]))).toBeNull();
    expect(parseFrame(message(1, 1, 1, [1, 2, 3, 4]))?.kind).toBe("rgba");
  });

  it("knows a frame that could not be decoded", () => {
    expect(parseFrame(message(2, 1920, 1080, []))?.kind).toBe("broken");
  });
});

describe("codecFromAnnexB", () => {
  it("builds the codec string from the SPS", () => {
    const sps = new Uint8Array([0, 0, 0, 1, 0x67, 0x42, 0xc0, 0x28, 0xff]);
    expect(codecFromAnnexB(sps)).toBe("avc1.42c028");
  });

  it("returns null without an SPS", () => {
    expect(codecFromAnnexB(new Uint8Array([0, 0, 1, 0x65, 1, 2, 3]))).toBeNull();
  });
});
