import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

import type { Backend } from "./backend";
import type { ConsentRequest, HostEvent, NearbyDevice, ViewerEvent } from "./types";

function single(selection: string | string[] | null): string | null {
  return Array.isArray(selection) ? (selection[0] ?? null) : selection;
}

export const tauriBackend: Backend = {
  getOverview: () => invoke("get_overview"),
  getSettings: () => invoke("get_settings"),
  saveSettings: (settings) => invoke("save_settings", { settings }),
  setUnattendedPassword: (password) => invoke("set_unattended_password", { password }),
  clearUnattendedPassword: () => invoke("clear_unattended_password"),
  setHosting: (enabled) => invoke("set_hosting", { enabled }),

  listNearby: () => invoke("list_nearby"),
  listSavedHosts: () => invoke("list_saved_hosts"),
  forgetSavedHost: (fingerprint) => invoke("forget_saved_host", { fingerprint }),

  openSession: (request) => invoke("open_session", { request }),
  sessionTarget: () => invoke("session_target"),
  connect: (decodeInCore, onEvent, onFrame) => {
    const events = new Channel<ViewerEvent>();
    events.onmessage = onEvent;
    const frames = new Channel<ArrayBuffer>();
    frames.onmessage = onFrame;
    return invoke("connect", { decodeInCore, events, frames });
  },
  sendInput: (sessionId, input) => invoke("send_input", { sessionId, input }),
  setQuality: (sessionId, quality) => invoke("set_quality", { sessionId, quality }),
  selectMonitor: (sessionId, monitorId) => invoke("select_monitor", { sessionId, monitorId }),
  requestKeyframe: (sessionId) => invoke("request_keyframe", { sessionId }),
  setClipboardSync: (sessionId, enabled) => invoke("set_clipboard_sync", { sessionId, enabled }),
  sendFileToHost: (sessionId, path) => invoke("send_file_to_host", { sessionId, path }),
  disconnect: (sessionId) => invoke("disconnect", { sessionId }),

  hostSessions: () => invoke("host_sessions"),
  endHostSession: (sessionId) => invoke("end_host_session", { sessionId }),
  endAllHostSessions: () => invoke("end_all_host_sessions"),
  setHostSessionPermissions: (sessionId, permissions) =>
    invoke("set_host_session_permissions", { sessionId, permissions }),
  sendFileToViewer: (sessionId, path) => invoke("send_file_to_viewer", { sessionId, path }),
  answerConsent: (requestId, answer) => invoke("answer_consent", { requestId, answer }),

  trustedDevices: () => invoke("trusted_devices"),
  revokeDevice: (fingerprint) => invoke("revoke_device", { fingerprint }),
  auditLog: (limit) => invoke("audit_log", { limit }),

  heartbeat: () => invoke("ui_heartbeat"),

  checkForUpdate: () => invoke("check_for_update"),
  installUpdate: () => invoke("install_update"),

  onHostEvent: (listener) => listen<HostEvent>("host-event", (e) => listener(e.payload)),
  onConsentRequest: (listener) =>
    listen<ConsentRequest>("consent-request", (e) => listener(e.payload)),
  onConsentClosed: (listener) => listen<string>("consent-closed", (e) => listener(e.payload)),
  onNearbyChanged: (listener) =>
    listen<NearbyDevice[]>("nearby-changed", (e) => listener(e.payload)),

  pickFile: async () => single(await open({ multiple: false, directory: false })),
  pickFolder: async () => single(await open({ multiple: false, directory: true })),
};
