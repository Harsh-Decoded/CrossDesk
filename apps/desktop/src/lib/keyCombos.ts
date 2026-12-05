import type { InputMessage } from "../api/types";

export interface KeyCombo {
  label: string;
  /** DOM key codes, pressed in this order and released in reverse. */
  codes: string[];
}

/** Shortcuts the local computer would catch itself, so they are sent from a menu. */
export const KEY_COMBOS: KeyCombo[] = [
  { label: "Ctrl+Alt+Del", codes: ["ControlLeft", "AltLeft", "Delete"] },
  { label: "Task Manager (Ctrl+Shift+Esc)", codes: ["ControlLeft", "ShiftLeft", "Escape"] },
  { label: "Switch windows (Alt+Tab)", codes: ["AltLeft", "Tab"] },
  { label: "Close window (Alt+F4)", codes: ["AltLeft", "F4"] },
  { label: "Start menu (Win)", codes: ["MetaLeft"] },
  { label: "Show desktop (Win+D)", codes: ["MetaLeft", "KeyD"] },
  { label: "Lock (Win+L)", codes: ["MetaLeft", "KeyL"] },
  { label: "Print Screen", codes: ["PrintScreen"] },
];

export function pressCombo(codes: string[], send: (input: InputMessage) => void): void {
  codes.forEach((code) => send({ kind: "key", code, pressed: true }));
  [...codes].reverse().forEach((code) => send({ kind: "key", code, pressed: false }));
}
