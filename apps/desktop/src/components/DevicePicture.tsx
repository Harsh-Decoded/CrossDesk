import type { ReactElement } from "react";

import type { Platform } from "../api/types";

/** lit: on the network. dark: not seen now. live: a person is connected, always amber. */
export type Lamp = "lit" | "dark" | "live";

const MONITOR = (
  <>
    <rect className="lamp" x="1" y="4" width="30" height="20" rx="3" />
    <rect className="lamp" x="9" y="26" width="14" height="2.5" rx="1.25" />
  </>
);

/** The small screen that stands for a device, on a grid of 32 by 32. Its sign says the system. */
const PICTURES: Record<Platform, ReactElement> = {
  windows: (
    <>
      {MONITOR}
      <path
        className="glow"
        d="M11.5 9.5h4v4h-4zM16.5 9.5h4v4h-4zM11.5 14.5h4v4h-4zM16.5 14.5h4v4h-4z"
      />
    </>
  ),
  linux: (
    <>
      {MONITOR}
      <path className="glow-line" d="M10.5 10l4.5 4l-4.5 4M16.5 18h5" strokeWidth="2" />
    </>
  ),
  android: (
    <>
      <rect className="lamp" x="7.5" y="1.5" width="17" height="29" rx="3.5" />
      <path className="glow" d="M11 18.5a5 5 0 0 1 10 0z" />
      <path className="glow-line" d="M12.2 12l1.5 2.2M19.8 12l-1.5 2.2" strokeWidth="1.2" />
    </>
  ),
  ios: (
    <>
      <rect className="lamp" x="7.5" y="1.5" width="17" height="29" rx="4.5" />
      <rect className="glow" x="12.5" y="4" width="7" height="2.2" rx="1.1" />
    </>
  ),
  unknown: MONITOR,
};

interface DevicePictureProps {
  platform: Platform;
  lamp: Lamp;
  size: number;
  /** The frame has colours of its own. */
  onFrame?: boolean;
}

export function DevicePicture({ platform, lamp, size, onFrame = false }: DevicePictureProps) {
  const place = onFrame ? "device-picture--frame" : "";
  return (
    <svg
      className={`device-picture device-picture--${lamp} ${place}`}
      width={size}
      height={size}
      viewBox="0 0 32 32"
      aria-hidden="true"
    >
      {PICTURES[platform]}
    </svg>
  );
}
