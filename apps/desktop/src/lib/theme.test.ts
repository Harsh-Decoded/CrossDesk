import { applyTheme, loadTheme, saveTheme } from "./theme";

describe("theme", () => {
  afterEach(() => localStorage.clear());

  it("follows the system until the user picks a theme", () => {
    expect(loadTheme()).toBe("system");
    saveTheme("dark");
    expect(loadTheme()).toBe("dark");
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("ignores unknown stored values", () => {
    localStorage.setItem("crossdesk.theme", "purple");
    expect(loadTheme()).toBe("system");
  });

  it("removes the override for the system theme", () => {
    applyTheme("light");
    applyTheme("system");
    expect(document.documentElement.dataset.theme).toBeUndefined();
  });
});
