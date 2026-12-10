// In-memory backend for running the UI in a plain browser and in tests.

import type { Backend } from "./backend";
import type {
  AuditRecord,
  ConnectRequest,
  ConsentRequest,
  HostEvent,
  HostSession,
  NearbyDevice,
  Overview,
  Permissions,
  SavedHost,
  Settings,
  TrustedDevice,
  ViewerEvent,
} from "./types";

const ALL: Permissions = {
  viewScreen: true,
  controlInput: true,
  clipboard: true,
  fileTransfer: true,
};

const now = () => Math.floor(Date.now() / 1000);

type Listener<T> = (value: T) => void;

class Emitter<T> {
  private listeners = new Set<Listener<T>>();

  subscribe(listener: Listener<T>) {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  emit(value: T) {
    this.listeners.forEach((listener) => listener(value));
  }
}

/** Draws a fake remote desktop as RGBA frames (kind 1 in the frame header). */
function fakeFrame(width: number, height: number, tick: number): ArrayBuffer {
  const header = 20;
  const buffer = new ArrayBuffer(header + width * height * 4);
  const view = new DataView(buffer);
  view.setUint8(0, 1);
  view.setUint8(1, 1);
  view.setUint32(4, width, true);
  view.setUint32(8, height, true);
  const pixels = new Uint8ClampedArray(buffer, header);
  const bar = (tick * 6) % width;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const i = (y * width + x) * 4;
      const onBar = Math.abs(x - bar) < 10;
      const taskbar = y > height - 28;
      pixels[i] = taskbar ? 30 : 40 + (x * 60) / width;
      pixels[i + 1] = taskbar ? 36 : 70 + (y * 80) / height;
      pixels[i + 2] = onBar ? 255 : taskbar ? 52 : 120;
      pixels[i + 3] = 255;
    }
  }
  return buffer;
}

interface MockOptions {
  /** What a session window connects to. */
  pending?: ConnectRequest;
  /** Called when the main window opens a session window. */
  onOpenSession?: (request: ConnectRequest) => void;
}

export function createMockBackend({ pending, onOpenSession }: MockOptions = {}) {
  const hostEvents = new Emitter<HostEvent>();
  const consentRequests = new Emitter<ConsentRequest>();
  const consentClosed = new Emitter<string>();
  const nearbyChanges = new Emitter<NearbyDevice[]>();
  const timers = new Map<string, ReturnType<typeof setInterval>>();
  let viewerEvents: Listener<ViewerEvent> | null = null;

  const overview: Overview = {
    deviceId: "K7QM-2XAD-4FTR",
    fingerprint: "a".repeat(64),
    deviceName: "Studio workstation",
    platform: "linux",
    port: 46464,
    addresses: ["192.168.1.24"],
    hosting: true,
    unattendedEnabled: false,
    warning: null,
  };
  let settings: Settings = {
    deviceName: overview.deviceName,
    port: 46464,
    allowAttended: true,
    unattendedPermissions: ALL,
    clipboardEnabled: true,
    fileTransferEnabled: true,
    downloadFolder: "/home/me/Downloads/CrossDesk",
    launchAtStartup: false,
    signInAccess: false,
    signInAccessAvailable: true,
  };
  const nearby: NearbyDevice[] = [
    {
      instance: "front-desk",
      name: "Front desk PC",
      deviceId: "M2PL-8QHT-ZX4C",
      platform: "windows",
      addresses: ["192.168.1.31:46464"],
    },
    {
      instance: "pixel",
      name: "Priya's Pixel",
      deviceId: "R9WD-3KUE-7BNA",
      platform: "android",
      addresses: ["192.168.1.48:46464"],
    },
  ];
  let saved: SavedHost[] = [
    {
      name: "Home office",
      address: "10.0.0.12:46464",
      fingerprint: "b".repeat(64),
      deviceId: "C4TX-QW8R-5LDM",
      platform: "windows",
      lastConnectedUnix: now() - 3600 * 5,
    },
  ];
  let trusted: TrustedDevice[] = [
    {
      name: "Ana's laptop",
      deviceId: "J3NB-6YFA-9QPS",
      fingerprint: "c".repeat(64),
      platform: "linux",
      permissions: ALL,
      addedAtUnix: now() - 86400 * 12,
      lastSeenUnix: now() - 86400,
    },
  ];
  const sessions: HostSession[] = [];
  const audit: AuditRecord[] = [
    {
      unixTime: now() - 86400,
      title: "Session started",
      device: "J3NB-6YFA-9QPS",
      detail: "Ana's laptop from 192.168.1.40, trusted device. Allowed: see the screen, control",
    },
    {
      unixTime: now() - 86000,
      title: "Session ended",
      device: "J3NB-6YFA-9QPS",
      detail: "The viewer ended the session.",
    },
    {
      unixTime: now() - 7200,
      title: "Failed sign-in",
      device: null,
      detail: "192.168.1.77, with the password",
    },
  ];

  const backend: Backend = {
    getOverview: async () => ({ ...overview, deviceName: settings.deviceName }),
    getSettings: async () => settings,
    saveSettings: async (next) => {
      settings = next;
    },
    setUnattendedPassword: async (password) => {
      if (password.length < 8) throw new Error("password must be at least 8 characters");
      overview.unattendedEnabled = true;
    },
    clearUnattendedPassword: async () => {
      overview.unattendedEnabled = false;
    },
    setHosting: async (enabled) => {
      overview.hosting = enabled;
    },

    listNearby: async () => nearby,
    listSavedHosts: async () => saved,
    forgetSavedHost: async (fingerprint) => {
      saved = saved.filter((host) => host.fingerprint !== fingerprint);
    },

    openSession: async (request) => onOpenSession?.(request),
    sessionTarget: async () => pending?.address ?? null,
    connect: async (_decodeInCore, onEvent: Listener<ViewerEvent>, onFrame) => {
      const request = pending;
      if (!request) throw new Error("This window has nothing to connect to.");
      if (request.method === "attended") {
        onEvent({ kind: "awaitingApproval", shortAuthCode: "418 902" });
        await new Promise((resolve) => setTimeout(resolve, 1200));
      }
      if (request.method === "password" && request.password !== "demo-password") {
        throw new Error("Wrong password or the device is not trusted.");
      }
      const sessionId = crypto.randomUUID();
      let tick = 0;
      timers.set(
        sessionId,
        setInterval(() => onFrame(fakeFrame(640, 360, tick++)), 100),
      );
      viewerEvents = onEvent;
      return {
        sessionId,
        host: { name: "Front desk PC", deviceId: "M2PL-8QHT-ZX4C", platform: "windows" },
        monitors: [
          { id: 0, name: "Dell U2723QE", width: 2560, height: 1440, primary: true },
          { id: 1, name: "Built-in display", width: 1920, height: 1080, primary: false },
        ],
        permissions: ALL,
        shortAuthCode: "418 902",
      };
    },
    sendInput: async () => {},
    setQuality: async () => {},
    selectMonitor: async () => {},
    requestKeyframe: async () => {},
    setClipboardSync: async () => {},
    sendFileToHost: async () => {},
    disconnect: async (sessionId) => {
      clearInterval(timers.get(sessionId));
      timers.delete(sessionId);
    },

    hostSessions: async () => sessions,
    endHostSession: async (sessionId) => {
      const index = sessions.findIndex((s) => s.sessionId === sessionId);
      if (index >= 0) sessions.splice(index, 1);
      hostEvents.emit({ kind: "sessionEnded", sessionId, reason: "You ended the session." });
    },
    endAllHostSessions: async () => {
      [...sessions].forEach((s) => void backend.endHostSession(s.sessionId));
    },
    setHostSessionPermissions: async (sessionId, permissions) => {
      const session = sessions.find((s) => s.sessionId === sessionId);
      if (session) session.permissions = permissions;
      hostEvents.emit({ kind: "permissionsChanged", sessionId, permissions });
    },
    sendFileToViewer: async () => {},
    answerConsent: async (_requestId, answer) => {
      if (!answer.allow) return;
      const session: HostSession = {
        sessionId: crypto.randomUUID(),
        viewer: { name: "Ana's laptop", deviceId: "J3NB-6YFA-9QPS", platform: "linux" },
        method: "attended",
        permissions: answer.permissions,
        address: "192.168.1.40",
      };
      sessions.push(session);
      hostEvents.emit({ kind: "sessionStarted", session });
    },

    trustedDevices: async () => trusted,
    revokeDevice: async (fingerprint) => {
      trusted = trusted.filter((d) => d.fingerprint !== fingerprint);
    },
    auditLog: async (limit) => audit.slice(0, limit),

    heartbeat: async () => {},
    checkForUpdate: async () => null,
    installUpdate: async () => {},

    onHostEvent: async (listener) => hostEvents.subscribe(listener),
    onConsentRequest: async (listener) => consentRequests.subscribe(listener),
    onConsentClosed: async (listener) => consentClosed.subscribe(listener),
    onNearbyChanged: async (listener) => nearbyChanges.subscribe(listener),

    pickFile: async () => "/home/me/report.pdf",
    pickFolder: async () => "/home/me/Downloads",
  };

  /** Test and preview helpers. */
  const simulate = {
    remoteEnded() {
      timers.forEach((timer) => clearInterval(timer));
      timers.clear();
      viewerEvents?.({ kind: "disconnected", reason: "The other computer ended the session." });
    },
    /** Returns the request's ID. */
    incomingRequest() {
      const requestId = crypto.randomUUID();
      consentRequests.emit({
        requestId,
        viewer: { name: "Ana's laptop", deviceId: "J3NB-6YFA-9QPS", platform: "linux" },
        address: "192.168.1.40",
        requested: ALL,
        shortAuthCode: "418 902",
      });
      return requestId;
    },
    /** The other device gave up waiting. */
    requestWithdrawn(requestId: string) {
      consentClosed.emit(requestId);
    },
  };

  return { backend, simulate };
}
