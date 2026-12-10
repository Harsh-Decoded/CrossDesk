import {
  ArrowLeft,
  Circle,
  ClipboardCheck,
  ClipboardX,
  Eye,
  FileUp,
  Keyboard,
  Maximize,
  Minimize,
  Monitor,
  Pin,
  PinOff,
  Power,
  Smartphone,
  Square,
} from "lucide-react";

import type { Permissions, Quality, ViewerSessionInfo } from "../../api/types";
import { IconButton } from "../../components/IconButton";
import { MenuButton, type MenuSection } from "../../components/MenuButton";
import {
  KEY_COMBOS,
  PHONE_ACTIONS,
  PHONE_BACK,
  PHONE_HOME,
  PHONE_RECENT_APPS,
  type KeyCombo,
} from "../../lib/keyCombos";
import type { SessionControls } from "./useSessionControls";

const QUALITIES: { value: Quality; label: string }[] = [
  { value: "smooth", label: "Smooth motion" },
  { value: "balanced", label: "Balanced" },
  { value: "sharp", label: "Sharp text" },
];

interface SessionToolbarProps {
  info: ViewerSessionInfo;
  permissions: Permissions;
  controls: SessionControls;
  onDisconnect: () => void;
  /** Only shown on the floating full-screen toolbar. */
  pin?: { pinned: boolean; toggle: () => void } | undefined;
}

function viewSections(info: ViewerSessionInfo, controls: SessionControls): MenuSection[] {
  const sections: MenuSection[] = [
    {
      title: "Size",
      items: [
        {
          label: "Fit to window",
          checked: controls.scale === "fit",
          onSelect: () => controls.setScale("fit"),
        },
        {
          label: "Original size",
          checked: controls.scale === "actual",
          onSelect: () => controls.setScale("actual"),
        },
      ],
    },
    {
      title: "Quality",
      items: QUALITIES.map(({ value, label }) => ({
        label,
        checked: controls.quality === value,
        onSelect: () => controls.setQuality(value),
      })),
    },
  ];
  if (info.monitors.length > 1) {
    sections.push({
      title: "Screen",
      items: info.monitors.map((monitor) => ({
        label: `${monitor.name} (${monitor.width}×${monitor.height})`,
        checked: controls.monitorId === monitor.id,
        onSelect: () => controls.selectMonitor(monitor.id),
      })),
    });
  }
  return sections;
}

/** Icon toolbar of a remote session, like the ones in other remote desktop apps. */
export function SessionToolbar({
  info,
  permissions,
  controls,
  onDisconnect,
  pin,
}: SessionToolbarProps) {
  const phone = info.host.platform === "android" || info.host.platform === "ios";
  const send = (combos: KeyCombo[]): MenuSection[] => [
    {
      items: combos.map((combo) => ({
        label: combo.label,
        onSelect: () => controls.sendKeys(combo.codes),
      })),
    },
  ];

  return (
    <div className="session-toolbar" role="toolbar" aria-label="Session tools">
      {!permissions.controlInput && (
        <span className="session-toolbar__badge" title="The other person has not allowed control">
          <Eye size={16} aria-hidden="true" />
          View only
        </span>
      )}
      {permissions.controlInput && phone && (
        <>
          <IconButton icon={ArrowLeft} label="Back" onClick={() => controls.sendKeys(PHONE_BACK)} />
          <IconButton icon={Circle} label="Home" onClick={() => controls.sendKeys(PHONE_HOME)} />
          <IconButton
            icon={Square}
            label="Recent apps"
            onClick={() => controls.sendKeys(PHONE_RECENT_APPS)}
          />
          <MenuButton icon={Smartphone} label="Phone actions" sections={send(PHONE_ACTIONS)} />
        </>
      )}
      {permissions.controlInput && !phone && (
        <MenuButton icon={Keyboard} label="Send keys" sections={send(KEY_COMBOS)} />
      )}
      <MenuButton icon={Monitor} label="View" sections={viewSections(info, controls)} />
      {permissions.clipboard && (
        <IconButton
          icon={controls.clipboardSync ? ClipboardCheck : ClipboardX}
          label={controls.clipboardSync ? "Clipboard shared" : "Clipboard not shared"}
          pressed={controls.clipboardSync}
          onClick={controls.toggleClipboard}
        />
      )}
      {permissions.fileTransfer && (
        <IconButton icon={FileUp} label="Send a file" onClick={controls.sendFile} />
      )}
      <IconButton
        icon={controls.fullscreen ? Minimize : Maximize}
        label={controls.fullscreen ? "Leave full screen" : "Full screen"}
        onClick={() => controls.setFullscreen(!controls.fullscreen)}
      />
      {pin && (
        <IconButton
          icon={pin.pinned ? PinOff : Pin}
          label={pin.pinned ? "Let the toolbar hide" : "Keep the toolbar visible"}
          pressed={pin.pinned}
          onClick={pin.toggle}
        />
      )}
      <span className="session-toolbar__divider" aria-hidden="true" />
      <IconButton icon={Power} label="Disconnect" danger onClick={onDisconnect} />
    </div>
  );
}
