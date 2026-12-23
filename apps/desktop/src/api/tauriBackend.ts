import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

import type { Backend } from "./backend";
import type { FileRow, SessionNews, Theme } from "./types";

export const tauriBackend: Backend = {
  getStart: () => invoke("get_start"),
  getFont: (index) => invoke("get_font", { index }),
  heartbeat: () => invoke("ui_heartbeat"),
  onThemeChanged: (listener) => listen<Theme>("theme-changed", (e) => listener(e.payload)),
  onFileChanged: (listener) => listen<FileRow>("file-changed", (e) => listener(e.payload)),
  closeFile: (fileId) => invoke("close_file", { fileId }),
  showFile: (fileId) => invoke("show_file", { fileId }),
  pickFile: () => open({ multiple: false, directory: false }),
  pickFolder: () => open({ multiple: false, directory: true }),

  getOverview: () => invoke("get_overview"),
  onOverviewChanged: (listener) => listen("overview-changed", listener),
  openSession: (target) => invoke("open_session", { target }),
  forgetDevice: (deviceId) => invoke("forget_device", { deviceId }),
  makeAsk: (deviceId) => invoke("make_ask", { deviceId }),
  answerAsk: (id, answer) => invoke("answer_ask", { id, answer }),
  allowPerson: (sessionId, right, on) => invoke("allow_person", { sessionId, right, on }),
  endPerson: (sessionId) => invoke("end_person", { sessionId }),
  endEveryone: () => invoke("end_everyone"),
  sendFileToPerson: (sessionId, path) => invoke("send_file_to_person", { sessionId, path }),
  stopFile: (fileId) => invoke("stop_file", { fileId }),
  checkPassword: (password, repeated) => invoke("check_password", { password, repeated }),
  setAccess: (access, password) => invoke("set_access", { access, password: password ?? null }),
  changeSetting: (change) => invoke("change_setting", { change }),
  openPrivacy: () => invoke("open_privacy"),
  checkForUpdate: () => invoke("check_for_update"),
  installUpdate: () => invoke("install_update"),

  sessionTarget: () => invoke("session_target"),
  connect: (password, decodeInCore, onNews, onPicture) => {
    const news = new Channel<SessionNews>();
    news.onmessage = onNews;
    const pictures = new Channel<ArrayBuffer>();
    pictures.onmessage = onPicture;
    return invoke("connect", { password, decodeInCore, news, pictures });
  },
  disconnect: () => invoke("disconnect"),
  sendInput: (input) => invoke("send_input", { input }),
  pressKeys: (codes) => invoke("press_keys", { codes }),
  setQuality: (quality) => invoke("set_quality", { quality }),
  selectScreen: (screenId) => invoke("select_screen", { screenId }),
  showPointer: (shown) => invoke("show_pointer", { shown }),
  requestKeyframe: () => invoke("request_keyframe"),
  hearSound: (on) => invoke("hear_sound", { on }),
  shareClipboard: (on) => invoke("share_clipboard", { on }),
  sendFileToDevice: (path) => invoke("send_file_to_device", { path }),
  stopSessionFile: (fileId) => invoke("stop_session_file", { fileId }),
};
