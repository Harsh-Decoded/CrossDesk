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

/** Buttons of a remote phone or tablet. Their codes are understood by the Android host. */
export const PHONE_ACTIONS: KeyCombo[] = [
  { label: "Notifications", codes: ["NotificationCenter"] },
  { label: "Lock screen", codes: ["ScreenLock"] },
  { label: "Take a screenshot", codes: ["PrintScreen"] },
  { label: "Power menu", codes: ["Power"] },
];

export const PHONE_BACK = ["BrowserBack"];
export const PHONE_HOME = ["BrowserHome"];
export const PHONE_RECENT_APPS = ["AppSwitch"];

export function pressCombo(codes: string[], send: (input: InputMessage) => void): void {
  codes.forEach((code) => send({ kind: "key", code, pressed: true }));
  [...codes].reverse().forEach((code) => send({ kind: "key", code, pressed: false }));
}
