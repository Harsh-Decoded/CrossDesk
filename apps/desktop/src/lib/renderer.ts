import { codecFromAnnexB, parseFrame } from "./frames";

/** True when the webview can decode H.264 itself (WebCodecs). */
export async function canDecodeH264(): Promise<boolean> {
  if (typeof VideoDecoder === "undefined") return false;
  try {
    const support = await VideoDecoder.isConfigSupported({ codec: "avc1.42c01f" });
    return support.supported === true;
  } catch {
    return false;
  }
}

/**
 * Draws frames from the core onto a canvas. H.264 goes through WebCodecs;
 * RGBA frames (already decoded in Rust) are painted directly.
 */
export class FrameRenderer {
  private decoder: VideoDecoder | null = null;
  private codec: string | null = null;
  private waitingForKeyframe = true;
  private readonly context: CanvasRenderingContext2D | null;

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly onResize: (width: number, height: number) => void,
    private readonly onDecodeError: () => void,
  ) {
    this.context = canvas.getContext("2d", { alpha: false });
  }

  push(buffer: ArrayBuffer): void {
    const frame = parseFrame(buffer);
    if (!frame || !this.context) return;
    if (frame.kind === "broken") {
      this.onDecodeError();
      return;
    }
    this.resize(frame.width, frame.height);
    if (frame.kind === "rgba") {
      const pixels = new Uint8ClampedArray(frame.payload);
      this.context.putImageData(new ImageData(pixels, frame.width, frame.height), 0, 0);
      return;
    }
    if (frame.keyframe) this.configure(frame.payload);
    if (!this.decoder || (this.waitingForKeyframe && !frame.keyframe)) return;
    this.waitingForKeyframe = false;
    this.decoder.decode(
      new EncodedVideoChunk({
        type: frame.keyframe ? "key" : "delta",
        timestamp: frame.timestampUs,
        data: frame.payload,
      }),
    );
  }

  close(): void {
    if (this.decoder && this.decoder.state !== "closed") this.decoder.close();
    this.decoder = null;
  }

  private resize(width: number, height: number) {
    if (this.canvas.width !== width || this.canvas.height !== height) {
      this.canvas.width = width;
      this.canvas.height = height;
      this.onResize(width, height);
    }
  }

  private configure(keyframe: Uint8Array) {
    const codec = codecFromAnnexB(keyframe) ?? "avc1.42c01f";
    if (this.decoder && this.decoder.state === "configured" && codec === this.codec) return;
    this.close();
    this.codec = codec;
    this.decoder = new VideoDecoder({
      output: (frame) => {
        this.context?.drawImage(frame, 0, 0, this.canvas.width, this.canvas.height);
        frame.close();
      },
      error: () => {
        this.waitingForKeyframe = true;
        this.onDecodeError();
      },
    });
    this.decoder.configure({ codec, optimizeForLatency: true });
    this.waitingForKeyframe = true;
  }
}
