// A core that is made of samples.json, for tests and for looking at the screens in a browser.
// It keeps what is changed, but it decides nothing: rules and texts belong to the real core.

import type { Backend, Unsubscribe } from "./backend";
import samples from "./samples.json";
import type {
  Attempt,
  Change,
  FileRow,
  Look,
  Note,
  Overview,
  Platform,
  RemoteScreen,
  SessionNews,
  Theme,
  UpdateState,
  Words,
} from "./types";

const VERSION = "1.3.2";
const CODE = "418 902";

interface Samples {
  brands: Record<string, { look: Look; words: Words }>;
  overviews: Record<string, Omit<Overview, "update">>;
  notes: Note[];
  remotes: Record<string, RemoteScreen>;
}

const SAMPLES = samples as unknown as Samples;

function sample<T>(all: Record<string, T>, name: string): T {
  const found = all[name];
  if (!found) throw new Error(`no sample "${name}", only ${Object.keys(all).join(", ")}`);
  return structuredClone(found);
}

export function sampleNote(kind: string): Note {
  return sample(Object.fromEntries(SAMPLES.notes.map((note) => [note.kind, note])), kind);
}

export interface SampleOptions {
  brand?: string;
  overview?: string;
  platform?: Platform;
  theme?: Theme;
  update?: UpdateState;
  problem?: string | null;
  /** The other device of a session window. */
  remote?: string;
  /** The message of a session window, or nothing for a session that starts at once. */
  note?: string | null;
  onOpenSession?: (target: string) => void;
  onPictures?: (show: (picture: ArrayBuffer) => void) => void;
}

/** Listeners of one event. */
class Listeners<T> {
  private readonly all = new Set<(value: T) => void>();

  add = (listener: (value: T) => void): Promise<Unsubscribe> => {
    this.all.add(listener);
    return Promise.resolve(() => void this.all.delete(listener));
  };

  tell(value: T) {
    this.all.forEach((listener) => listener(value));
  }
}

export interface SampleCore {
  backend: Backend;
  /** Changes what the main window shows, as if it happened in the core. */
  change: (change: (overview: Overview) => void) => void;
  fileMoved: (file: FileRow) => void;
  /** Sends news to the session window. */
  tell: (news: SessionNews) => void;
}

export function createSampleCore(options: SampleOptions = {}): SampleCore {
  const brand = sample(SAMPLES.brands, options.brand ?? "crossdesk");
  const remote = sample(SAMPLES.remotes, options.remote ?? "computer");
  const platform = options.platform ?? "linux";
  const overview: Overview = {
    ...sample(SAMPLES.overviews, options.overview ?? "alone"),
    update: options.update ?? { kind: "upToDate" },
  };
  const overviewChanged = new Listeners<void>();
  const fileChanged = new Listeners<FileRow>();
  const themeChanged = new Listeners<Theme>();
  const news = new Listeners<SessionNews>();
  const done = () => Promise.resolve();

  const change = async (edit: (overview: Overview) => void) => {
    edit(overview);
    overviewChanged.tell();
  };
  const withoutFile = (fileId: string) =>
    change((now) => {
      now.files = now.files.filter((file) => file.id !== fileId);
    });

  const connect = async (): Promise<Attempt> => {
    if (options.note === "connecting" || options.note === "waiting") {
      if (options.note === "waiting") news.tell({ kind: "waiting", value: sampleNote("waiting") });
      return new Promise<Attempt>(() => undefined);
    }
    if (options.note) return { kind: "refused", value: sampleNote(options.note) };
    return { kind: "started", value: { ...remote, sessionId: "sample", code: CODE } };
  };

  const backend: Backend = {
    getStart: async () => ({
      ...brand,
      platform,
      version: VERSION,
      theme: options.theme ?? "system",
      fonts: [],
      hasSignInAccess: platform === "windows",
      problem: options.problem ?? null,
    }),
    getFont: async () => new ArrayBuffer(0),
    heartbeat: done,
    onThemeChanged: themeChanged.add,
    onFileChanged: fileChanged.add,
    closeFile: withoutFile,
    showFile: done,
    pickFile: async () => "/home/sam/floor-plan.pdf",
    pickFolder: async () => "/home/sam/Received",

    getOverview: async () => structuredClone(overview),
    onOverviewChanged: overviewChanged.add,
    openSession: async (target) => {
      options.onOpenSession?.(target);
      return { kind: "opened" };
    },
    forgetDevice: (deviceId) =>
      change(({ devices }) => {
        devices.saved = devices.saved.filter((device) => device.id !== deviceId);
        devices.near.forEach((device) => {
          if (device.id === deviceId) Object.assign(device, { saved: false, when: "" });
        });
      }),
    makeAsk: (deviceId) =>
      change(({ devices }) => {
        [...devices.near, ...devices.saved]
          .filter((device) => device.id === deviceId)
          .forEach((device) => Object.assign(device, { trusted: false }));
        devices.trusted = devices.trusted.filter((device) => device.id !== deviceId);
      }),
    answerAsk: () =>
      change((now) => {
        now.ask = null;
      }),
    allowPerson: (sessionId, right, on) =>
      change(({ people }) => {
        people.persons
          .filter((person) => person.sessionId === sessionId)
          .forEach((person) => (person.rights[right] = on));
      }),
    endPerson: (sessionId) =>
      change(({ people }) => {
        people.persons = people.persons.filter((person) => person.sessionId !== sessionId);
      }),
    endEveryone: () =>
      change(({ people }) => {
        people.persons = [];
      }),
    sendFileToPerson: done,
    stopFile: withoutFile,
    checkPassword: async (password, repeated) =>
      password === repeated ? null : "The two passwords are not the same.",
    setAccess: (access, password) =>
      change((now) => {
        now.access.choice = access;
        if (password) {
          Object.assign(now.access, { passwordSet: true, passwordRights: password.rights });
        }
      }),
    changeSetting: async (setting: Change) => {
      await change((now) => {
        if (setting.kind === "deviceName") now.here.name = setting.value;
        else if (setting.kind === "signInAccess") now.access.signInAccess = setting.value;
        else if (setting.kind === "port") now.settings.port = Number(setting.value);
        else Object.assign(now.settings, { [setting.kind]: setting.value });
      });
      if (setting.kind === "theme") themeChanged.tell(setting.value);
    },
    openPrivacy: done,
    checkForUpdate: () =>
      change((now) => {
        if (now.update.kind === "unknown") now.update = { kind: "upToDate" };
      }),
    installUpdate: done,

    sessionTarget: async () => ({
      id: remote.deviceId,
      name: remote.name,
      platform: remote.platform,
      note: sampleNote("connecting"),
    }),
    connect: async (_password, _decodeInCore, onNews, onPicture) => {
      await news.add(onNews);
      options.onPictures?.(onPicture);
      return connect();
    },
    disconnect: async () => news.tell({ kind: "ended", value: sampleNote("endedHere") }),
    sendInput: done,
    pressKeys: done,
    setQuality: done,
    selectScreen: done,
    showPointer: done,
    requestKeyframe: done,
    shareClipboard: done,
    sendFileToDevice: done,
    stopSessionFile: done,
  };

  return {
    backend,
    change: (edit) => void change(edit),
    fileMoved: (file) => fileChanged.tell(file),
    tell: (value) => news.tell(value),
  };
}
