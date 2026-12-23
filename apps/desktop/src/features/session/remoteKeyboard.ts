import type { PageInput } from "../../api/types";

/** The keys that are down on the other computer. */
export class RemoteKeyboard {
  private readonly held = new Set<string>();

  constructor(private readonly send: (input: PageInput) => void) {}

  onKeyDown = (event: KeyboardEvent) => {
    event.preventDefault();
    if (event.repeat) return;
    this.held.add(event.code);
    this.send({ kind: "key", code: event.code, pressed: true });
  };

  onKeyUp = (event: KeyboardEvent) => {
    event.preventDefault();
    this.letGo(event.code);
  };

  releaseAll = () => this.held.forEach((code) => this.letGo(code));

  /** Does nothing for a key that is not down there, for example one that went down elsewhere. */
  private letGo(code: string) {
    if (this.held.delete(code)) this.send({ kind: "key", code, pressed: false });
  }
}
