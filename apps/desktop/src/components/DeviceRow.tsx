import type { ReactNode } from "react";

import type { Platform } from "../api/types";
import { platformName } from "../lib/format";

interface DeviceRowProps {
  name: string;
  platform: Platform;
  deviceId: string | null;
  detail?: string;
  /** Buttons shown on the right, e.g. Connect or Forget. */
  children: ReactNode;
}

/** One device in a list: who it is, then what you can do with it. */
export function DeviceRow({ name, platform, deviceId, detail, children }: DeviceRowProps) {
  return (
    <li className="device-row">
      <span className="device-row__name">
        {name}
        <small>{[platformName(platform), detail].filter(Boolean).join(" · ")}</small>
      </span>
      {deviceId && <span className="device-row__id">{deviceId}</span>}
      <span className="device-row__actions">{children}</span>
    </li>
  );
}
