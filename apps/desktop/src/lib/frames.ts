// Binary frame messages from the core (see src-tauri/src/session_view.rs).

export const FRAME_HEADER_BYTES = 20;

/** In the order of their numbers in the message. "broken" says that a frame could not be decoded. */
const KINDS = ["h264", "rgba", "broken"] as const;

export interface VideoFrameMessage {
  kind: (typeof KINDS)[number];
  keyframe: boolean;
  width: number;
  height: number;
  timestampUs: number;
  payload: Uint8Array;
}

export function parseFrame(buffer: ArrayBuffer): VideoFrameMessage | null {
  if (buffer.byteLength < FRAME_HEADER_BYTES) return null;
  const view = new DataView(buffer);
  const kind = KINDS[view.getUint8(0)];
  if (!kind) return null;
  const width = view.getUint32(4, true);
  const height = view.getUint32(8, true);
  const payload = new Uint8Array(buffer, FRAME_HEADER_BYTES);
  if (kind === "rgba" && payload.byteLength !== width * height * 4) return null;
  return {
    kind,
    keyframe: view.getUint8(1) === 1,
    width,
    height,
    timestampUs: Number(view.getBigUint64(12, true)),
    payload,
  };
}

/**
 * Builds a WebCodecs codec string (e.g. "avc1.42c01f") from the SPS in an
 * Annex-B access unit, or returns null when the unit has no SPS.
 */
export function codecFromAnnexB(data: Uint8Array): string | null {
  for (let i = 0; i + 4 < data.length; i++) {
    const threeByteStart = data[i] === 0 && data[i + 1] === 0 && data[i + 2] === 1;
    if (!threeByteStart) continue;
    const header = data[i + 3] ?? 0;
    if ((header & 0x1f) === 7 && i + 6 < data.length) {
      const hex = (value: number | undefined) => (value ?? 0).toString(16).padStart(2, "0");
      return `avc1.${hex(data[i + 4])}${hex(data[i + 5])}${hex(data[i + 6])}`;
    }
  }
  return null;
}
