// Shapes shared with the Rust backend (see src-tauri/src/dto.rs).

export type Platform = "windows" | "linux" | "android" | "ios" | "unknown";

export interface Permissions {
  viewScreen: boolean;
  controlInput: boolean;
  clipboard: boolean;
  fileTransfer: boolean;
}

export interface Overview {
  deviceId: string;
  fingerprint: string;
  deviceName: string;
  platform: Platform;
  port: number;
  addresses: string[];
  hosting: boolean;
  unattendedEnabled: boolean;
  warning: string | null;
}

export interface Settings {
  deviceName: string;
  port: number;
  allowAttended: boolean;
  unattendedPermissions: Permissions;
  clipboardEnabled: boolean;
  fileTransferEnabled: boolean;
  downloadFolder: string;
  launchAtStartup: boolean;
  /** Windows only: people may connect while nobody is signed in. */
  signInAccess: boolean;
  signInAccessAvailable: boolean;
}

export interface Peer {
  name: string;
  deviceId: string;
  platform: Platform;
}

export interface NearbyDevice {
  instance: string;
  name: string;
  deviceId: string | null;
  platform: Platform;
  addresses: string[];
}

export interface SavedHost {
  name: string;
  address: string;
  fingerprint: string;
  deviceId: string;
  platform: Platform;
  lastConnectedUnix: number;
}

export type AuthMethod = "attended" | "password" | "trustedDevice";

export interface ConnectRequest {
  /** IP address, host name or device ID. */
  address: string;
  method: AuthMethod;
  password?: string;
  remember: boolean;
}

export interface Monitor {
  id: number;
  name: string;
  width: number;
  height: number;
  primary: boolean;
}

export interface ViewerSessionInfo {
  sessionId: string;
  host: Peer;
  monitors: Monitor[];
  permissions: Permissions;
  shortAuthCode: string;
}

export interface Transfer {
  sessionId: string;
  transferId: string;
  fileName: string;
  direction: "upload" | "download";
  bytesDone: number;
  bytesTotal: number;
  state: "inProgress" | "completed" | "failed";
  detail: string | null;
}

export type ViewerEvent =
  | { kind: "awaitingApproval"; shortAuthCode: string }
  | { kind: "permissionsChanged"; permissions: Permissions }
  | { kind: "clipboardReceived" }
  | { kind: "disconnected"; reason: string }
  | { kind: "transfer"; transfer: Transfer };

export interface HostSession {
  sessionId: string;
  viewer: Peer;
  method: AuthMethod;
  permissions: Permissions;
  address: string;
}

export type HostEvent =
  | { kind: "sessionStarted"; session: HostSession }
  | { kind: "sessionEnded"; sessionId: string; reason: string }
  | { kind: "permissionsChanged"; sessionId: string; permissions: Permissions }
  | { kind: "authenticationFailed"; address: string }
  | { kind: "transfer"; transfer: Transfer };

export interface ConsentRequest {
  requestId: string;
  viewer: Peer;
  address: string;
  requested: Permissions;
  shortAuthCode: string;
}

export interface ConsentAnswer {
  allow: boolean;
  permissions: Permissions;
  trustDevice: boolean;
}

export interface TrustedDevice {
  name: string;
  deviceId: string;
  fingerprint: string;
  platform: Platform;
  permissions: Permissions;
  addedAtUnix: number;
  lastSeenUnix: number | null;
}

export interface AuditRecord {
  unixTime: number;
  title: string;
  device: string | null;
  detail: string;
}

export type MouseButtonName = "left" | "right" | "middle" | "back" | "forward";

export type InputMessage =
  | { kind: "move"; x: number; y: number }
  | { kind: "button"; button: MouseButtonName; pressed: boolean }
  | { kind: "wheel"; dx: number; dy: number }
  | { kind: "key"; code: string; pressed: boolean }
  | { kind: "text"; text: string };

export type Quality = "smooth" | "balanced" | "sharp";

export type Unsubscribe = () => void;

export interface UpdateInfo {
  version: string;
  notes: string | null;
}
