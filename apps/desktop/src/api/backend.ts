import type {
  AuditRecord,
  ConnectRequest,
  ConsentAnswer,
  ConsentRequest,
  HostEvent,
  HostSession,
  InputMessage,
  NearbyDevice,
  Overview,
  Permissions,
  Quality,
  SavedHost,
  Settings,
  TrustedDevice,
  Unsubscribe,
  UpdateInfo,
  ViewerEvent,
  ViewerSessionInfo,
} from "./types";

/** Everything the UI can ask of the CrossDesk core. Implemented by Tauri and by a mock. */
export interface Backend {
  getOverview(): Promise<Overview>;
  getSettings(): Promise<Settings>;
  saveSettings(settings: Settings): Promise<void>;
  setUnattendedPassword(password: string): Promise<void>;
  clearUnattendedPassword(): Promise<void>;
  setHosting(enabled: boolean): Promise<void>;

  listNearby(): Promise<NearbyDevice[]>;
  listSavedHosts(): Promise<SavedHost[]>;
  forgetSavedHost(fingerprint: string): Promise<void>;

  connect(
    request: ConnectRequest,
    onEvent: (event: ViewerEvent) => void,
    onFrame: (frame: ArrayBuffer) => void,
  ): Promise<ViewerSessionInfo>;
  sendInput(sessionId: string, input: InputMessage): Promise<void>;
  setQuality(sessionId: string, quality: Quality): Promise<void>;
  selectMonitor(sessionId: string, monitorId: number): Promise<void>;
  requestKeyframe(sessionId: string): Promise<void>;
  setClipboardSync(sessionId: string, enabled: boolean): Promise<void>;
  sendFileToHost(sessionId: string, path: string): Promise<void>;
  disconnect(sessionId: string): Promise<void>;

  hostSessions(): Promise<HostSession[]>;
  endHostSession(sessionId: string): Promise<void>;
  endAllHostSessions(): Promise<void>;
  setHostSessionPermissions(sessionId: string, permissions: Permissions): Promise<void>;
  sendFileToViewer(sessionId: string, path: string): Promise<void>;
  answerConsent(requestId: string, answer: ConsentAnswer): Promise<void>;

  trustedDevices(): Promise<TrustedDevice[]>;
  revokeDevice(fingerprint: string): Promise<void>;
  auditLog(limit: number): Promise<AuditRecord[]>;

  checkForUpdate(): Promise<UpdateInfo | null>;
  installUpdate(): Promise<void>;

  onHostEvent(listener: (event: HostEvent) => void): Promise<Unsubscribe>;
  onConsentRequest(listener: (request: ConsentRequest) => void): Promise<Unsubscribe>;
  onNearbyChanged(listener: (devices: NearbyDevice[]) => void): Promise<Unsubscribe>;

  pickFile(): Promise<string | null>;
  pickFolder(): Promise<string | null>;
}
