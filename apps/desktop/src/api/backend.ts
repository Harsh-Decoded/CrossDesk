import type {
  Access,
  Answer,
  Attempt,
  Change,
  FileRow,
  NewPassword,
  Opening,
  Overview,
  PageInput,
  Quality,
  Right,
  SessionNews,
  SessionTarget,
  Start,
  Theme,
} from "./types";

export type Unsubscribe = () => void;

/** Everything a page can ask of the core. Implemented by Tauri, and by samples in a browser. */
export interface Backend {
  getStart(): Promise<Start>;
  /** The file of the font with this number in `Start.fonts`. */
  getFont(index: number): Promise<ArrayBuffer>;
  /** Tells the app that this page still responds; see src-tauri/src/watchdog.rs. */
  heartbeat(): Promise<void>;
  onThemeChanged(listener: (theme: Theme) => void): Promise<Unsubscribe>;
  onFileChanged(listener: (file: FileRow) => void): Promise<Unsubscribe>;
  closeFile(fileId: string): Promise<void>;
  showFile(fileId: string): Promise<void>;
  pickFile(): Promise<string | null>;
  pickFolder(): Promise<string | null>;

  // The main window
  getOverview(): Promise<Overview>;
  onOverviewChanged(listener: () => void): Promise<Unsubscribe>;
  /** Opens a window that connects to a listed device, or to a typed ID, name or address. */
  openSession(target: string): Promise<Opening>;
  forgetDevice(deviceId: string): Promise<void>;
  makeAsk(deviceId: string): Promise<void>;
  answerAsk(id: string, answer: Answer): Promise<void>;
  /** Turns one right on or off. The core keeps the others as they are. */
  allowPerson(sessionId: string, right: Right, on: boolean): Promise<void>;
  endPerson(sessionId: string): Promise<void>;
  endEveryone(): Promise<void>;
  sendFileToPerson(sessionId: string, path: string): Promise<void>;
  stopFile(fileId: string): Promise<void>;
  /** What is wrong with a new password, or nothing. */
  checkPassword(password: string, repeated: string): Promise<string | null>;
  setAccess(access: Access, password?: NewPassword): Promise<void>;
  changeSetting(change: Change): Promise<void>;
  openPrivacy(): Promise<void>;
  /** Looks for a newer version now. The overview tells what was found. */
  checkForUpdate(): Promise<void>;
  installUpdate(): Promise<void>;

  // A session window. The core knows which session belongs to which window.
  sessionTarget(): Promise<SessionTarget>;
  /** Calling it again stops the attempt before. */
  connect(
    password: string | null,
    decodeInCore: boolean,
    onNews: (news: SessionNews) => void,
    onPicture: (picture: ArrayBuffer) => void,
  ): Promise<Attempt>;
  /** Ends the session. The news says so at once. */
  disconnect(): Promise<void>;
  sendInput(input: PageInput): Promise<void>;
  pressKeys(codes: number[]): Promise<void>;
  setQuality(quality: Quality): Promise<void>;
  selectScreen(screenId: number): Promise<void>;
  /** Later sessions start like that, too. */
  showPointer(shown: boolean): Promise<void>;
  requestKeyframe(): Promise<void>;
  /** Off means that the other device sends no sound any more. */
  hearSound(on: boolean): Promise<void>;
  shareClipboard(on: boolean): Promise<void>;
  sendFileToDevice(path: string): Promise<void>;
  stopSessionFile(fileId: string): Promise<void>;
}
