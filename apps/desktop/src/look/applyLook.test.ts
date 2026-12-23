import { afterEach, describe, expect, it, vi } from "vitest";

import { createSampleCore } from "../api/sampleBackend";
import { PageLook, lookVariables } from "./applyLook";

const lookOf = async (brand: string) => (await createSampleCore({ brand }).backend.getStart()).look;
const page = () => document.documentElement.style;

afterEach(() => vi.unstubAllGlobals());

/** A system that is light or dark, and can change. */
function stubSystem(dark: boolean) {
  const system = Object.assign(new EventTarget(), { matches: dark });
  vi.stubGlobal("matchMedia", () => system);
  return (next: boolean) => {
    system.matches = next;
    system.dispatchEvent(new Event("change"));
  };
}

describe("lookVariables", () => {
  it("gives the page and the frame their own colours", async () => {
    const look = await lookOf("crossdesk");
    const variables = lookVariables(look, false);
    expect(variables["--on-fill"]).toBe(look.light.onFill);
    expect(variables["--f-on-main"]).toBe(look.light.frame.onMain);
    expect(variables["--corner"]).toBe(`${look.corners.small}px`);
  });

  it("uses the font of the company, and the one of the system without it", async () => {
    expect(lookVariables(await lookOf("solenne"), false)["--font"]).toMatch(/^"[^"]+", 'Segoe UI/);
    expect(lookVariables(await lookOf("crossdesk"), false)["--font"]).toMatch(/^'Segoe UI/);
  });

  it("a colour can only be a colour, never a rule of its own", async () => {
    const look = await lookOf("crossdesk");
    expect(Object.values(lookVariables(look, true)).join()).not.toMatch(/[;{}]|url\(/);
  });
});

describe("PageLook", () => {
  it("follows the system until the person chooses", async () => {
    const setSystemDark = stubSystem(false);
    const look = await lookOf("crossdesk");
    const pageLook = new PageLook(look);
    pageLook.apply("system");
    expect(page().getPropertyValue("--sheet")).toBe(look.light.sheet);
    setSystemDark(true);
    expect(page().getPropertyValue("--sheet")).toBe(look.dark.sheet);
    pageLook.apply("light");
    setSystemDark(true);
    expect(page().getPropertyValue("--sheet")).toBe(look.light.sheet);
    expect(page().colorScheme).toBe("light");
  });
});
