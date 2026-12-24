import { act, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, describe, expect, it } from "vitest";

import { createSampleCore, sampleNote, type SampleOptions } from "../api/sampleBackend";
import type { FileRow } from "../api/types";
import { MainWindow } from "../features/main/MainWindow";
import { SessionWindow } from "../features/session/SessionWindow";
import { lookVariables } from "../look/applyLook";
import { renderPage } from "../test/renderPage";
import styles from "./app.css?raw";

type Page = Awaited<ReturnType<typeof renderPage>>;

/** What a shape needs to be seen on its ground (WCAG 2.2, 1.4.11). */
const ENOUGH_CONTRAST = 3;

const BRANDS = ["crossdesk", "fennick", "marrow", "oakfen", "quillmoor", "solenne"];
const LOOKS = BRANDS.flatMap((brand) => [
  { brand, theme: "light" as const },
  { brand, theme: "dark" as const },
]);

const FILE: FileRow = {
  id: "file-1",
  sessionId: "sample",
  name: "floor-plan.pdf",
  note: "Sending, 40%",
  percent: 40,
  busy: true,
  problem: false,
  action: "cancel",
  actionLabel: "Cancel",
  path: null,
  over: false,
};

const press =
  (name: string) =>
  ({ user }: Page) =>
    user.click(screen.getByRole("button", { name }));

/** The other device says yes while a password is typed here. */
async function startWhileTyping({ backend, user }: Page) {
  const { backend: other } = createSampleCore();
  let allow: () => void = () => undefined;
  backend.connect.mockImplementationOnce(async (...request) => {
    request[2]({ kind: "waiting", value: sampleNote("waiting") });
    await new Promise<void>((resolve) => (allow = resolve));
    return other.connect(...request);
  });
  await user.click(screen.getByRole("button", { name: "Ask again" }));
  await user.type(screen.getByLabelText("Password of Front desk PC"), "corr");
  await act(async () => allow());
}

interface Place {
  place: string;
  /** Something that can only be reached there. */
  has: string;
  window: ReactNode;
  options?: SampleOptions;
  goThere?: (page: Page) => Promise<void>;
}

const PLACES: Place[] = [
  { place: "this computer", has: "End", window: <MainWindow />, options: { overview: "one" } },
  { place: "the question", has: "Allow", window: <MainWindow />, options: { overview: "asked" } },
  { place: "settings", has: "Choose…", window: <MainWindow />, goThere: press("Settings") },
  { place: "a session", has: "Clipboard", window: <SessionWindow /> },
  { place: "a menu", has: "Sharp text", window: <SessionWindow />, goThere: press("View") },
  { place: "full screen", has: "Keep", window: <SessionWindow />, goThere: press("Full screen") },
  {
    place: "a file on its way",
    has: "Cancel",
    window: <SessionWindow />,
    goThere: ({ fileMoved }) => fileMoved(FILE),
  },
  {
    place: "the password",
    has: "Connect",
    window: <SessionWindow />,
    options: { note: "needsPassword" },
  },
  {
    place: "the hint on the picture",
    has: "Click the picture to type there",
    window: <SessionWindow />,
    options: { note: "noAnswer" },
    goThere: startWhileTyping,
  },
];

const added: HTMLStyleElement[] = [];
afterEach(() => added.splice(0).forEach((style) => style.remove()));

/** The tests have no styles of their own. */
async function addStyles(options: SampleOptions) {
  const { look } = await createSampleCore(options).backend.getStart();
  const variables = Object.entries(lookVariables(look, options.theme === "dark"));
  const style = document.createElement("style");
  style.textContent = `:root { ${variables.map((entry) => entry.join(": ")).join("; ")} } ${styles}`;
  document.head.append(style);
  added.push(style);
}

/** Red, green and blue, or nothing for a colour that can be seen through. */
function solid(color: string): number[] | null {
  const parts = color.match(/[\d.]+/g)?.map(Number) ?? [];
  return parts.length === 3 || parts[3] === 1 ? parts.slice(0, 3) : null;
}

function brightness(color: number[]): number {
  const [red = 0, green = 0, blue = 0] = color.map((part) => {
    const share = part / 255;
    return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

function contrast(one: number[], other: number[]): number {
  const [low = 0, high = 0] = [brightness(one), brightness(other)].sort((a, b) => a - b);
  return (high + 0.05) / (low + 0.05);
}

/** The colour behind an element, or behind its content. */
function groundOf(element: Element | null): number[] {
  if (!element) throw new Error("nothing has a colour");
  return solid(getComputedStyle(element).backgroundColor) ?? groundOf(element.parentElement);
}

/** What is wrong with the ring around the element that has the keyboard, or nothing. */
function ringProblem(element: Element): string | null {
  const field = element.closest(".connect-field");
  const ringed = field && element.matches("input") ? field : element;
  const { outlineStyle, outlineWidth, outlineColor, outlineOffset } = getComputedStyle(ringed);
  const name = `${ringed.className || ringed.tagName} "${ringed.textContent}"`;
  if (outlineStyle !== "solid") return `${name}: the web view picks the ring`;
  if (outlineWidth !== "2px") return `${name}: the ring is ${outlineWidth} wide`;
  const color = solid(outlineColor);
  if (!color) return `${name}: the ring has no colour of its own (${outlineColor})`;
  const isInside = parseFloat(outlineOffset) < 0;
  const ratio = contrast(color, groundOf(isInside ? ringed : ringed.parentElement));
  return ratio < ENOUGH_CONTRAST ? `${name}: contrast ${ratio.toFixed(1)}` : null;
}

/** What can have the keyboard. The picture of the other device has no ring, it fills the window. */
const reachable = () =>
  [...document.querySelectorAll<HTMLElement>("button, input, select")].filter(
    (element) => !element.matches(":disabled"),
  );

describe.each(LOOKS)("the ring around what has the keyboard ($brand, $theme)", (look) => {
  it.each(PLACES)("can be seen in $place", async ({ has, window, options, goThere }) => {
    await addStyles(look);
    const page = await renderPage(window, { ...options, ...look });
    await goThere?.(page);
    const elements = reachable();
    expect(elements.map((element) => element.textContent)).toContain(has);
    const problems = elements.map((element) => {
      act(() => element.focus());
      expect(element).toHaveFocus();
      return ringProblem(element);
    });
    expect(problems.filter(Boolean)).toEqual([]);
  });
});
