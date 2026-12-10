export type ThemeChoice = "system" | "light" | "dark";

const STORAGE_KEY = "crossdesk.theme";
const CHOICES: ThemeChoice[] = ["system", "light", "dark"];

export function loadTheme(): ThemeChoice {
  const stored = localStorage.getItem(STORAGE_KEY);
  return CHOICES.find((choice) => choice === stored) ?? "system";
}

/** "system" follows the operating system; the CSS handles it with prefers-color-scheme. */
export function applyTheme(choice: ThemeChoice): void {
  if (choice === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = choice;
}

export function saveTheme(choice: ThemeChoice): void {
  localStorage.setItem(STORAGE_KEY, choice);
  applyTheme(choice);
}

/** Keeps every open window on the same theme. */
export function followThemeChanges(): () => void {
  const onStorage = (event: StorageEvent) => {
    if (event.key === STORAGE_KEY) applyTheme(loadTheme());
  };
  window.addEventListener("storage", onStorage);
  return () => window.removeEventListener("storage", onStorage);
}
