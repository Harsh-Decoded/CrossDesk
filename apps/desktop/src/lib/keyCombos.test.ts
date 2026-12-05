import type { InputMessage } from "../api/types";
import { KEY_COMBOS, pressCombo } from "./keyCombos";

describe("pressCombo", () => {
  it("presses keys in order and releases them in reverse", () => {
    const sent: InputMessage[] = [];
    pressCombo(["ControlLeft", "AltLeft", "Delete"], (input) => sent.push(input));
    expect(sent).toEqual([
      { kind: "key", code: "ControlLeft", pressed: true },
      { kind: "key", code: "AltLeft", pressed: true },
      { kind: "key", code: "Delete", pressed: true },
      { kind: "key", code: "Delete", pressed: false },
      { kind: "key", code: "AltLeft", pressed: false },
      { kind: "key", code: "ControlLeft", pressed: false },
    ]);
  });

  it("offers Ctrl+Alt+Del first", () => {
    expect(KEY_COMBOS[0]?.label).toBe("Ctrl+Alt+Del");
  });
});
