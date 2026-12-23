import type { Platform } from "../../api/types";
import { DevicePicture } from "../../components/DevicePicture";

interface OtherDeviceProps {
  name: string;
  platform: Platform;
  /** The other device shows the same code during a session. */
  code?: string;
}

/** Which device this window shows. */
export function OtherDevice({ name, platform, code }: OtherDeviceProps) {
  return (
    <div className="other-device" data-tauri-drag-region>
      <DevicePicture platform={platform} lamp="lit" size={22} onFrame />
      <h1 className="other-device__name one-line" title={name} data-tauri-drag-region>
        {name}
      </h1>
      {code && <p className="other-device__code">Code {code}</p>}
    </div>
  );
}
