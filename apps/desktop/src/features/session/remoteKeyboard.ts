import type { PageInput, Platform } from "../../api/types";

/** Mute, quieter and louder. Some browsers leave out "Audio". */
const VOLUME_KEYS = new Set([
  "AudioVolumeMute",
  "AudioVolumeDown",
  "AudioVolumeUp",
  "VolumeMute",
  "VolumeDown",
  "VolumeUp",
]);

/** The sound of the other computer comes out here, so these keys belong to this computer. */
function isForThisComputer({ code, key }: KeyboardEvent): boolean {
  // The keys of some keyboards and headsets have no place on the keyboard, only a meaning.
  return VOLUME_KEYS.has(code) || VOLUME_KEYS.has(key);
}

/** The keys that are down on the other computer. */
export class RemoteKeyboard {
  private readonly held = new Set<string>();

  constructor(
    private readonly here: Platform,
    private readonly send: (input: PageInput) => void,
  ) {}

  onKeyDown = (event: KeyboardEvent) => {
    if (isForThisComputer(event)) return;
    event.preventDefault();
    if (event.repeat) return;
    // Windows has no AltGr of its own: it presses the left Ctrl key too, just before. The other
    // computer would take that for a shortcut, and AltGr and Q would not type "@" there.
    if (this.here === "windows" && event.key === "AltGraph") this.letGo("ControlLeft");
    this.held.add(event.code);
    this.send({ kind: "key", code: event.code, pressed: true });
  };

  onKeyUp = (event: KeyboardEvent) => {
    if (!isForThisComputer(event)) event.preventDefault();
    this.letGo(event.code);
  };

  releaseAll = () => this.held.forEach((code) => this.letGo(code));

  /** Does nothing for a key that is not down there, for example one that went down elsewhere. */
  private letGo(code: string) {
    if (this.held.delete(code)) this.send({ kind: "key", code, pressed: false });
  }
}
