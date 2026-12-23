import type { Backend } from "../api/backend";
import type { Start, Theme } from "../api/types";

/** Where CrossDesk 1.3.2 and earlier kept the theme. Now it is one of the settings. */
const OLD_KEY = "crossdesk.theme";
const THEMES: Theme[] = ["system", "light", "dark"];

/** Moves the theme of an earlier version into the settings, once. Returns the theme to start with. */
export async function takeOverOldTheme(backend: Backend, start: Start): Promise<Theme> {
  const kept = localStorage.getItem(OLD_KEY);
  // An app that could not start cannot save anything.
  if (kept === null || start.problem) return start.theme;

  const old = THEMES.find((theme) => theme === kept);
  // A theme that was chosen in this version counts more.
  const theme = old && start.theme === "system" ? old : start.theme;
  try {
    if (theme !== start.theme) await backend.changeSetting({ kind: "theme", value: theme });
  } catch {
    // The old theme is still there, so the next start tries again.
    return start.theme;
  }
  localStorage.removeItem(OLD_KEY);
  return theme;
}
