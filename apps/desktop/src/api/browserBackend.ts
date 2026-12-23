// The screens in a plain browser: `pnpm dev`, then for example
//   http://localhost:1420/?brand=oakfen&overview=two&theme=dark
//   http://localhost:1420/?window=session&remote=phone&note=waiting
//   http://localhost:1420/?window=session&sound=none
// The names are those in samples.json.

import type { Backend } from "./backend";
import { createSampleCore } from "./sampleBackend";
import type { Platform, Theme, UpdateState } from "./types";
import { FRAME_HEADER_BYTES } from "../lib/frames";

const PICTURE_EVERY_MS = 500;

export function browserBackend(address: URLSearchParams): Backend {
  const remote = address.get("remote") ?? "computer";
  const { backend } = createSampleCore({
    brand: address.get("brand") ?? "crossdesk",
    overview: address.get("overview") ?? "alone",
    platform: (address.get("platform") as Platform | null) ?? "linux",
    theme: (address.get("theme") as Theme | null) ?? "system",
    update: updateState(address.get("update")),
    problem: address.get("problem"),
    remote,
    note: address.get("note"),
    isSilent: address.get("sound") === "none",
    onOpenSession: () => window.open("?window=session", "_blank"),
    onPictures: (show) => {
      const picture = samplePicture(remote === "phone");
      if (picture) setInterval(() => show(picture), PICTURE_EVERY_MS);
    },
  });
  return backend;
}

/** `update=1.4.0` is ready, `update=unknown` has no answer yet, and without it all is up to date. */
function updateState(name: string | null): UpdateState {
  if (!name) return { kind: "upToDate" };
  return name === "unknown" ? { kind: "unknown" } : { kind: "ready", value: name };
}

/** A desktop with one window, or a phone, as the core would send it. */
function samplePicture(isPhone: boolean): ArrayBuffer | null {
  const [width, height] = isPhone ? [540, 1170] : [1920, 1080];
  const canvas = document.createElement("canvas");
  Object.assign(canvas, { width, height });
  const context = canvas.getContext("2d");
  if (!context) return null;
  context.fillStyle = isPhone ? "#fbfaf7" : "#41677e";
  context.fillRect(0, 0, width, height);
  context.fillStyle = "#ffffff";
  context.fillRect(width * 0.09, height * 0.08, width * 0.72, height * 0.6);
  context.fillStyle = "#e9eef1";
  context.fillRect(0, height * 0.95, width, height * 0.05);

  const pixels = context.getImageData(0, 0, width, height).data;
  const buffer = new ArrayBuffer(FRAME_HEADER_BYTES + pixels.length);
  const header = new DataView(buffer);
  header.setUint8(0, 1);
  header.setUint8(1, 1);
  header.setUint32(4, width, true);
  header.setUint32(8, height, true);
  new Uint8Array(buffer).set(pixels, FRAME_HEADER_BYTES);
  return buffer;
}
