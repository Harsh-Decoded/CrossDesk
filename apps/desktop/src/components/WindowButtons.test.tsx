import { act, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { currentWindow } from "../api/appWindow";
import { WindowButtons } from "./WindowButtons";

afterEach(() => vi.restoreAllMocks());

const button = (name: string) => screen.queryByRole("button", { name });
const resize = () => act(async () => void window.dispatchEvent(new Event("resize")));

describe("the button that maximises the window", () => {
  it("restores the window while it is maximised, however that happened", async () => {
    const isMaximized = vi.spyOn(currentWindow(), "isMaximized").mockResolvedValue(false);
    render(<WindowButtons />);
    await resize();
    expect(button("Maximise")).toBeVisible();

    isMaximized.mockResolvedValue(true);
    await resize();
    expect(button("Restore")).toBeVisible();
    expect(button("Maximise")).not.toBeInTheDocument();

    isMaximized.mockResolvedValue(false);
    await resize();
    expect(button("Maximise")).toBeVisible();
  });

  it("knows it from the start, for example in the window of a session that has ended", async () => {
    vi.spyOn(currentWindow(), "isMaximized").mockResolvedValue(true);
    await act(async () => void render(<WindowButtons />));
    expect(button("Restore")).toBeVisible();
  });

  it("an answer that comes late does not count", async () => {
    let answerFirst: (isMaximized: boolean) => void = () => undefined;
    const isMaximized = vi.spyOn(currentWindow(), "isMaximized");
    isMaximized.mockReturnValueOnce(new Promise((resolve) => (answerFirst = resolve)));
    isMaximized.mockResolvedValue(true);
    render(<WindowButtons />);
    await resize();
    await act(async () => answerFirst(false));
    expect(button("Restore")).toBeVisible();
  });

  it("stays the normal one when the window does not answer", async () => {
    vi.spyOn(currentWindow(), "isMaximized").mockRejectedValue("not allowed");
    await act(async () => void render(<WindowButtons />));
    expect(button("Maximise")).toBeVisible();
  });
});
