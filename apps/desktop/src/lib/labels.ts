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

const AUDIT_LABELS: Record<string, string> = {
  session_started: "Session started",
  session_ended: "Session ended",
  authentication_failed: "Failed sign-in",
  device_trusted: "Device trusted",
  device_revoked: "Access removed",
  file_received: "File received",
  settings_changed: "Settings changed",
};

export function describeAuditKind(kind: string): string {
  return AUDIT_LABELS[kind] ?? kind;
}
