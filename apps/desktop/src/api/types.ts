// What the core sends to the pages and gets back: the JSON of cdrp-app and cdrp-presentation.
// samples.json holds real answers in these shapes. Ready texts come from the core, so a page
// never puts a sentence together.

// ---------------------------------------------------------------- the brand

/** The colours of the frame: title bar, device list and tools. */
export interface FrameRoles {
  bg: string;
  ink: string;
  muted: string;
  picked: string;
  field: string;
  fieldInk: string;
  fieldMuted: string;
  main: string;
  onMain: string;
  link: string;
  lit: string;
  onLit: string;
  unlit: string;
  onUnlit: string;
  live: string;
  onLive: string;
  close: string;
  onClose: string;
  pale: boolean;
}

/** What each colour is for. See "Colours are roles" in docs/design/DESIGN.md. */
export interface Roles {
  dark: boolean;
  sheet: string;
  page: string;
  group: string;
  card: string;
  button: string;
  ink: string;
  muted: string;
  pageMuted: string;
  fill: string;
  onFill: string;
  link: string;
  lit: string;
  onLit: string;
  unlit: string;
  onUnlit: string;
  live: string;
  onLive: string;
  rest: string;
  track: string;
  knob: string;
  danger: string;
  frame: FrameRoles;
}

export interface LogoPicture {
  width: number;
  height: number;
  /** It replaces the name instead of standing beside it. */
  isWide: boolean;
  paths: { data: string; evenOdd: boolean }[];
}

export interface Look {
  company: string;
  logo: LogoPicture | null;
  corners: { small: number; large: number; phone: number; sheet: number };
  font: string | null;
  headingFont: string | null;
  help: string | null;
  privacy: string | null;
  canConnect: boolean;
  canBeSeen: boolean;
  light: Roles;
  dark: Roles;
}

export type Theme = "system" | "light" | "dark";
export type Quality = "smooth" | "balanced" | "sharp";
export type Access = "ask" | "askOrPassword" | "onlyPassword" | "nobody";
export type LogFilter = "all" | "visit" | "failed" | "file" | "change";
export type Platform = "windows" | "linux" | "android" | "ios" | "unknown";

export interface Choice<Id extends string = string> {
  id: Id;
  label: string;
}

export interface AccessWords {
  access: Access;
  label: string;
  shortLabel: string;
  meaning: string;
  detail: string;
}

export interface Words {
  company: string;
  /** "computer" */
  here: string;
  access: AccessWords[];
  logFilters: Choice<LogFilter>[];
  qualities: Choice<Quality>[];
  themes: Choice<Theme>[];
  mayHear: string;
  mayControl: string;
  mayClipboard: string;
  mayFiles: string;
  /** Below "Share the sound" in the settings. */
  soundHint: string;
  firstStart: string;
  noNetwork: string;
  notSaved: string;
  nothingFound: string;
  severalFound: string;
}

/** What a window needs before it can draw anything. */
export interface Start {
  look: Look;
  words: Words;
  platform: Platform;
  version: string;
  theme: Theme;
  fonts: { family: string; weight: number }[];
  hasSignInAccess: boolean;
  /** The app could not start: show only this. */
  problem: string | null;
}

// ---------------------------------------------------------------- the main window

export interface Notice {
  title: string;
  text: string;
}

/** What a connected person may do. Seeing the screen is always part of it. */
export interface Rights {
  /** Hear what the device plays. Never its microphone. */
  hear: boolean;
  control: boolean;
  clipboard: boolean;
  files: boolean;
}

export type Right = keyof Rights;

export interface AccessState {
  choice: Access;
  passwordSet: boolean;
  passwordText: string;
  passwordRights: Rights;
  signInAccess: boolean;
  problem: Notice | null;
}

/** Someone who waits for an answer. */
export interface Ask {
  id: string;
  title: string;
  about: string;
  name: string;
  platform: Platform;
  code: string;
  codeHint: string;
  rights: Rights;
  /** Its app can play the sound, and this device shares its own. Only then is hearing offered. */
  canHear: boolean;
}

export interface Person {
  sessionId: string;
  deviceId: string;
  name: string;
  platform: Platform;
  about: string;
  summary: string;
  address: string;
  how: string;
  rights: Rights;
  /** Its app can play the sound of this device. Older ones cannot. */
  canHear: boolean;
  /** It really can use the mouse and keyboard here now, not only was allowed to. */
  controls: boolean;
  endLabel: string;
}

export interface Device {
  id: string;
  name: string;
  platform: Platform;
  system: string;
  about: string;
  address: string;
  near: boolean;
  saved: boolean;
  trusted: boolean;
  when: string;
  last: string;
  lastVisit: string;
  may: string;
  rule: string;
  /** Everything the search field looks through, in small letters. */
  search: string;
}

/** The lines on a phone have two more buttons and a hint, which never come to a computer. */
export interface FileRow {
  id: string;
  sessionId: string;
  name: string;
  note: string;
  percent: number;
  busy: boolean;
  problem: boolean;
  action: "cancel" | "show" | "close";
  actionLabel: string;
  /** Where received files were saved. */
  paths: string[];
  /** The line goes away by itself. */
  over: boolean;
}

export interface ActivityRow {
  kind: "visit" | "failed" | "file" | "change" | "trusted";
  filter: LogFilter;
  what: string;
  who: string;
  deviceId: string;
  at: string;
  day: string;
  time: string;
  note: string;
  long: string;
  outcome: string;
  summary: string;
}

export interface ActivityDay {
  name: string;
  minutes: number;
  percent: number;
  text: string;
}

export interface Activity {
  total: string;
  caption: string;
  days: ActivityDay[];
  recent: ActivityRow[];
  rows: ActivityRow[];
}

export interface SettingsState {
  shareSound: boolean;
  shareClipboard: boolean;
  shareFiles: boolean;
  downloadFolder: string;
  port: number;
  theme: Theme;
  startAtSignIn: boolean;
}

/** What is known about a newer version. */
export type UpdateState =
  /** Nobody has looked yet, or the update server did not answer the last time. */
  | { kind: "unknown" }
  | { kind: "upToDate" }
  /** The number of the version that can be installed. */
  | { kind: "ready"; value: string };

export interface Overview {
  here: { id: string; name: string; platform: Platform; about: string; addresses: string[] };
  access: AccessState;
  ask: Ask | null;
  people: { title: string; summary: string; persons: Person[] };
  devices: {
    near: Device[];
    saved: Device[];
    trusted: Device[];
    trustedSummary: string;
    /** What stands in the list of trusted devices while it is empty. */
    noneTrusted: string;
  };
  files: FileRow[];
  activity: Activity;
  settings: SettingsState;
  update: UpdateState;
}

/** One setting and its new value. */
export type Change =
  | { kind: "deviceName"; value: string }
  | { kind: "shareSound"; value: boolean }
  | { kind: "shareClipboard"; value: boolean }
  | { kind: "shareFiles"; value: boolean }
  | { kind: "downloadFolder"; value: string }
  | { kind: "port"; value: string }
  | { kind: "theme"; value: Theme }
  | { kind: "startAtSignIn"; value: boolean }
  | { kind: "signInAccess"; value: boolean };

export interface NewPassword {
  password: string;
  rights: Rights;
}

export interface Answer {
  allow: boolean;
  rights: Rights;
  /** Let this device in without asking from now on. */
  always: boolean;
}

/** If the typed name does not say for sure which device is meant, the IDs to choose from come back. */
export type Opening = { kind: "opened" } | { kind: "several"; value: string[] };

// ---------------------------------------------------------------- the session window

/** One calm message before or after a session. */
export interface Note {
  kind: string;
  title: string;
  text: string;
  code: string | null;
  codeHint: string;
  busy: boolean;
  /** The label of the password field, if a password helps now. */
  password: string | null;
  again: string | null;
  close: string;
  canForget: boolean;
  /** The device answered, so its picture is lit. */
  isThere: boolean;
}

export interface SessionTarget {
  id: string;
  name: string;
  platform: Platform;
  note: Note;
}

/** An entry of the menu "Keys", or a button of a phone. */
export interface KeyAction {
  id: string;
  label: string;
  keys: string;
  codes: number[];
}

export interface RemoteScreen {
  deviceId: string;
  name: string;
  platform: Platform;
  isPhone: boolean;
  rights: Rights;
  screens: { id: number; label: string }[];
  /** The ID of the screen that a session shows at the start. */
  firstScreen: number | null;
  /** Whether its mouse pointer is seen. `null` when that cannot be chosen there. */
  showsPointer: boolean | null;
  keys: KeyAction[];
  buttons: KeyAction[];
}

export interface StartedSession extends RemoteScreen {
  sessionId: string;
  code: string;
}

export type Attempt =
  | { kind: "started"; value: StartedSession }
  | { kind: "refused"; value: Note }
  /** The window was closed, or another attempt took over. */
  | { kind: "cancelled" };

export type SessionNews =
  | { kind: "waiting"; value: Note }
  | { kind: "rights"; value: Rights }
  | { kind: "clipboardReceived" }
  /** Why nothing is heard, although the sound is on. Nothing if it can be heard. */
  | { kind: "noSound"; value: string | null }
  | { kind: "ended"; value: Note };

export type MouseButtonName = "left" | "right" | "middle" | "back" | "forward";

export type PageInput =
  | { kind: "move"; x: number; y: number }
  | { kind: "button"; button: MouseButtonName; pressed: boolean }
  | { kind: "wheel"; dx: number; dy: number }
  | { kind: "key"; code: string; pressed: boolean };
