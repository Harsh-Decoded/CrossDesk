// Turns the look of a brand into CSS variables. The style sheet uses only these, so it holds no
// colour of its own.

import type { Look, Roles, Theme } from "../api/types";

const SYSTEM_FONT =
  "'Segoe UI Variable Text', 'Segoe UI', -apple-system, BlinkMacSystemFont, 'Adwaita Sans', " +
  "Cantarell, system-ui, sans-serif";

/** "onFill" becomes "on-fill". */
const cssName = (role: string) => role.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);

const fontList = (family: string | null) =>
  family ? `${JSON.stringify(family)}, ${SYSTEM_FONT}` : SYSTEM_FONT;

function colors(roles: object, prefix: string): [string, string][] {
  return Object.entries(roles)
    .filter((entry): entry is [string, string] => typeof entry[1] === "string")
    .map(([role, color]) => [`--${prefix}${cssName(role)}`, color]);
}

/** `--sheet` and so on for a page, `--f-bg` and so on for the frame around it. */
export function lookVariables(look: Look, dark: boolean): Record<string, string> {
  const roles: Roles = dark ? look.dark : look.light;
  const font = fontList(look.font);
  return {
    ...Object.fromEntries([...colors(roles, ""), ...colors(roles.frame, "f-")]),
    "--corner": `${look.corners.small}px`,
    "--outer": `${look.corners.large}px`,
    "--font": font,
    "--head-font": look.headingFont ? fontList(look.headingFont) : font,
  };
}

const prefersDark = () => window.matchMedia?.("(prefers-color-scheme: dark)");

/** Colours the page, and again when the system changes between light and dark. */
export class PageLook {
  private theme: Theme = "system";

  constructor(private readonly look: Look) {
    prefersDark()?.addEventListener("change", () => this.apply(this.theme));
  }

  apply(theme: Theme): void {
    this.theme = theme;
    const dark = theme === "system" ? (prefersDark()?.matches ?? false) : theme === "dark";
    const { style } = document.documentElement;
    style.colorScheme = dark ? "dark" : "light";
    Object.entries(lookVariables(this.look, dark)).forEach(([name, value]) =>
      style.setProperty(name, value),
    );
  }
}
