import { afterEach, describe, expect, it, vi } from "vitest";

import { createSampleCore, type SampleOptions } from "../api/sampleBackend";
import { takeOverOldTheme } from "./oldTheme";

const OLD_KEY = "crossdesk.theme";

afterEach(() => localStorage.clear());

/** Starts the app after an update from 1.3.2, where `old` was chosen. */
async function startAfterUpdate(old: string | null, options: SampleOptions = {}) {
  if (old !== null) localStorage.setItem(OLD_KEY, old);
  const { backend } = createSampleCore(options);
  const changeSetting = vi.spyOn(backend, "changeSetting");
  const start = await backend.getStart();
  return { changeSetting, takeOver: () => takeOverOldTheme(backend, start) };
}

describe("the theme of 1.3.2", () => {
  it("is moved into the settings once", async () => {
    const { changeSetting, takeOver } = await startAfterUpdate("dark");
    expect(await takeOver()).toBe("dark");
    expect(changeSetting).toHaveBeenCalledExactlyOnceWith({ kind: "theme", value: "dark" });
    expect(localStorage.getItem(OLD_KEY)).toBeNull();
    await takeOver();
    expect(changeSetting).toHaveBeenCalledOnce();
  });

  it("changes nothing on a new computer", async () => {
    const { changeSetting, takeOver } = await startAfterUpdate(null, { theme: "light" });
    expect(await takeOver()).toBe("light");
    expect(changeSetting).not.toHaveBeenCalled();
  });

  it("does not replace a theme that was chosen since then", async () => {
    const { changeSetting, takeOver } = await startAfterUpdate("dark", { theme: "light" });
    expect(await takeOver()).toBe("light");
    expect(changeSetting).not.toHaveBeenCalled();
    expect(localStorage.getItem(OLD_KEY)).toBeNull();
  });

  it("is forgotten when it is not a theme", async () => {
    const { changeSetting, takeOver } = await startAfterUpdate("purple");
    expect(await takeOver()).toBe("system");
    expect(changeSetting).not.toHaveBeenCalled();
    expect(localStorage.getItem(OLD_KEY)).toBeNull();
  });

  it("stays for the next start when it could not be saved", async () => {
    const { changeSetting, takeOver } = await startAfterUpdate("dark");
    changeSetting.mockRejectedValueOnce("This could not be saved. Try again.");
    expect(await takeOver()).toBe("system");
    expect(await takeOver()).toBe("dark");
    expect(localStorage.getItem(OLD_KEY)).toBeNull();
  });

  it("waits when the app could not start", async () => {
    const { changeSetting, takeOver } = await startAfterUpdate("dark", { problem: "No folder." });
    expect(await takeOver()).toBe("system");
    expect(changeSetting).not.toHaveBeenCalled();
    expect(localStorage.getItem(OLD_KEY)).toBe("dark");
  });
});
