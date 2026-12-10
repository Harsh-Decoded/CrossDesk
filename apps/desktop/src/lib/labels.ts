import type { Permissions } from "../api/types";

export const PERMISSION_LABELS: { key: keyof Permissions; label: string }[] = [
  { key: "viewScreen", label: "See the screen" },
  { key: "controlInput", label: "Use the mouse and keyboard" },
  { key: "clipboard", label: "Share the clipboard" },
  { key: "fileTransfer", label: "Send and receive files" },
];

export function permissionSummary(permissions: Permissions): string[] {
  return PERMISSION_LABELS.filter(({ key }) => permissions[key]).map(({ label }) => label);
}
