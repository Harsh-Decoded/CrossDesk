import { act, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { createSampleCore, sampleNote, type SampleOptions } from "../../api/sampleBackend";
import type { Attempt, FileRow, SessionNews } from "../../api/types";
import { renderPage } from "../../test/renderPage";
import { SessionWindow } from "./SessionWindow";

const open = (options?: SampleOptions) => renderPage(<SessionWindow />, options);
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const heading = (name: string | RegExp) => screen.getByRole("heading", { name });
const remoteScreen = () => screen.getByLabelText(/^The screen of/);
const tools = () => within(screen.getByRole("toolbar", { name: "Session tools" }));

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
};

afterEach(() => vi.useRealTimers());

describe("connecting", () => {
  it("shows the code to compare while someone is asked", async () => {
    await open({ note: "waiting" });
    const note = sampleNote("waiting");
    expect(heading(note.title)).toBeVisible();
    expect(screen.getByText(note.code ?? "no code")).toBeVisible();
  });

  it("shows that it works on it before the other device answers", async () => {
    await open({ note: "connecting" });
    expect(screen.getByRole("progressbar", { name: "Connecting" })).toBeVisible();
    expect(button("Cancel")).toBeVisible();
  });

  it("connects once with nothing typed, and later with the password", async () => {
    const { backend, user } = await open({ note: "needsPassword" });
    expect(backend.connect).toHaveBeenCalledOnce();
    expect(backend.connect.mock.calls[0]?.[0]).toBeNull();
    await user.type(screen.getByLabelText("Password of Front desk PC"), "correct horse{Enter}");
    expect(backend.connect.mock.calls[1]?.[0]).toBe("correct horse");
  });

  it("forgets a password that did not work", async () => {
    const { user } = await open({ note: "wrongPassword" });
    await user.type(screen.getByLabelText("Password of Front desk PC"), "wrong{Enter}");
    expect(screen.getByLabelText("Password of Front desk PC")).toHaveValue("");
  });

  it("asks again", async () => {
    const { backend, user } = await open({ note: "noAnswer" });
    await user.click(button("Ask again"));
    expect(backend.connect).toHaveBeenCalledTimes(2);
    expect(backend.connect.mock.calls[1]?.[0]).toBeNull();
  });

  it("does not offer to go on when another device answers", async () => {
    const { user } = await open({ note: "different" });
    expect(heading("This may not be Front desk PC")).toBeVisible();
    expect(screen.queryByRole("button", { name: /again|Connect/ })).not.toBeInTheDocument();
    expect(screen.queryByLabelText(/Password/)).not.toBeInTheDocument();
    await user.click(button("Forget this device…"));
    expect(heading("Forget Front desk PC?")).toHaveFocus();
  });

  it("says what went wrong when the window cannot ask the core", async () => {
    const { backend, user } = await open({ note: "noAnswer" });
    backend.connect.mockRejectedValueOnce("The app is closing.");
    await user.click(button("Ask again"));
    expect(screen.getByText("The app is closing.")).toBeVisible();
  });

  it("an earlier attempt changes nothing any more", async () => {
    const { backend, user } = await open({ note: "needsPassword" });
    let answerFirst: (attempt: Attempt) => void = () => undefined;
    let firstNews: (news: SessionNews) => void = () => undefined;
    backend.connect.mockImplementationOnce((_password, _decode, onNews) => {
      firstNews = onNews;
      return new Promise((resolve) => (answerFirst = resolve));
    });
    const password = () => screen.getByLabelText("Password of Front desk PC");
    await user.type(password(), "first{Enter}");
    await act(async () => answerFirst({ kind: "refused", value: sampleNote("noAnswer") }));
    await user.type(password(), "second{Enter}");
    await act(async () => firstNews({ kind: "ended", value: sampleNote("lost") }));
    expect(heading(sampleNote("needsPassword").title)).toBeVisible();
  });

  it("news that arrives before the answer still counts", async () => {
    const { backend, user } = await open({ note: "noAnswer" });
    const { backend: other } = createSampleCore();
    backend.connect.mockImplementationOnce(async (password, decode, onNews, onPicture) => {
      onNews({ kind: "rights", value: { control: false, clipboard: false, files: false } });
      return other.connect(password, decode, onNews, onPicture);
    });
    await user.click(button("Ask again"));
    expect(tools().getByText("Only watching")).toBeVisible();
  });
});

describe("during a session", () => {
  it("shows the name and the code of the other device", async () => {
    await open();
    expect(heading("Front desk PC")).toBeVisible();
    expect(screen.getByText("Code 418 902")).toBeVisible();
    expect(remoteScreen()).toHaveFocus();
  });

  it("asks for a whole picture, because the first one can be missed", async () => {
    const { backend } = await open();
    expect(backend.requestKeyframe).toHaveBeenCalled();
  });

  it("offers only what the other device allows, also when that changes", async () => {
    const { tell } = await open();
    expect(tools().getByRole("button", { name: "Keys" })).toBeVisible();
    await tell({ kind: "rights", value: { control: false, clipboard: false, files: true } });
    expect(tools().getByText("Only watching")).toBeVisible();
    expect(tools().queryByRole("button", { name: "Keys" })).not.toBeInTheDocument();
    expect(tools().queryByRole("button", { name: "Clipboard" })).not.toBeInTheDocument();
    expect(tools().getByRole("button", { name: "Send a file" })).toBeVisible();
  });

  it("sends no keys when it may only watch", async () => {
    const { backend } = await open({ remote: "watching" });
    fireEvent.keyDown(remoteScreen(), { code: "KeyA" });
    expect(backend.sendInput).not.toHaveBeenCalled();
  });

  it("releases held keys when the screen loses the focus", async () => {
    const { backend } = await open();
    fireEvent.keyDown(remoteScreen(), { code: "ControlLeft" });
    fireEvent.blur(remoteScreen());
    expect(backend.sendInput).toHaveBeenLastCalledWith({
      kind: "key",
      code: "ControlLeft",
      pressed: false,
    });
  });

  it("the menu of keys works with the keyboard and gives the focus back", async () => {
    const { backend, user } = await open();
    await user.click(button("Keys"));
    const entries = screen.getAllByRole("menuitem");
    expect(entries[0]).toHaveFocus();
    await user.keyboard("{ArrowUp}");
    expect(entries.at(-1)).toHaveFocus();
    await user.keyboard("{Home}{ArrowDown}{Enter}");
    expect(backend.pressKeys).toHaveBeenCalledOnce();
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(remoteScreen()).toHaveFocus();
  });

  it("Escape closes a menu and changes nothing", async () => {
    const { backend, user } = await open();
    await user.click(button("View"));
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(backend.setQuality).not.toHaveBeenCalled();
  });

  it("keys go to the other device again after going from one menu to the next", async () => {
    const { user } = await open();
    await user.click(button("Keys"));
    await user.click(button("View"));
    expect(screen.getAllByRole("menu")).toHaveLength(1);
    await user.click(screen.getByRole("menuitemradio", { name: "Sharp text" }));
    expect(remoteScreen()).toHaveFocus();
  });

  it("keys go to the other device again when another tool closes a menu", async () => {
    const { user } = await open();
    await user.click(button("Keys"));
    await user.click(button("Clipboard"));
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(remoteScreen()).toHaveFocus();
  });

  it("a menu that was opened with the keyboard gives the focus back to its button", async () => {
    const { user } = await open();
    button("Keys").focus();
    await user.keyboard("{Enter}{Escape}");
    expect(button("Keys")).toHaveFocus();
    await user.keyboard("{Enter}");
    await user.click(remoteScreen());
    expect(remoteScreen()).toHaveFocus();
  });

  it("keys go to the other device after a click on a file, and after its line is gone", async () => {
    const { fileMoved, user } = await open();
    await fileMoved({ ...FILE, busy: false, action: "show", actionLabel: "Show" });
    await user.click(button("Show"));
    expect(remoteScreen()).toHaveFocus();
    await fileMoved({ ...FILE, busy: false, action: "close", actionLabel: "Close" });
    const close = within(screen.getByRole("status", { name: "Files" })).getByText("Close");
    close.focus();
    await user.keyboard("{Enter}");
    expect(screen.queryByText("floor-plan.pdf")).not.toBeInTheDocument();
    expect(remoteScreen()).toHaveFocus();
  });

  it("keys go to the other device after changing to full screen with the keyboard", async () => {
    const { user } = await open();
    button("Full screen").focus();
    await user.keyboard("{Enter}");
    expect(button("Leave full screen")).toBeVisible();
    expect(remoteScreen()).toHaveFocus();
  });

  it("changes the quality and the screen", async () => {
    const { backend, user } = await open();
    await user.click(button("View"));
    await user.click(screen.getByRole("menuitemradio", { name: "Sharp text" }));
    await user.click(button("View"));
    expect(screen.getByRole("menuitemradio", { name: "Sharp text" })).toBeChecked();
    await user.click(screen.getByRole("menuitemradio", { name: /^Screen 2/ }));
    expect(backend.setQuality).toHaveBeenCalledWith("sharp");
    expect(backend.selectScreen).toHaveBeenCalledWith(2);
  });

  it("ticks the screen that the other device shows first", async () => {
    const { backend, user } = await open({ note: "noAnswer" });
    const { backend: other } = createSampleCore();
    backend.connect.mockImplementationOnce(async (...request) => {
      const answer = await other.connect(...request);
      if (answer.kind === "started") answer.value.firstScreen = 2;
      return answer;
    });
    await user.click(button("Ask again"));
    await user.click(button("View"));
    expect(screen.getByRole("menuitemradio", { name: /^Screen 1/ })).not.toBeChecked();
    expect(screen.getByRole("menuitemradio", { name: /^Screen 2/ })).toBeChecked();
  });

  it("a phone has its own buttons", async () => {
    const { backend, user } = await open({ remote: "phone" });
    await user.click(button("Back"));
    expect(backend.pressKeys).toHaveBeenCalledOnce();
    await user.click(button("Phone"));
    expect(screen.getByRole("menuitem", { name: /Notifications/ })).toBeVisible();
  });

  it("shows only the files of this session, and stops one", async () => {
    const { backend, fileMoved, user } = await open();
    await fileMoved({ ...FILE, id: "other", name: "other.pdf", sessionId: "another" });
    expect(screen.queryByText("other.pdf")).not.toBeInTheDocument();
    await fileMoved(FILE);
    expect(screen.getByRole("progressbar", { name: /floor-plan.pdf/ })).toBeVisible();
    await user.click(button("Cancel"));
    expect(backend.stopSessionFile).toHaveBeenCalledWith("file-1");
  });

  it("keeps the tools at hand in full screen, and hides them after a moment", async () => {
    await open();
    vi.useFakeTimers();
    fireEvent.click(button("Full screen"));
    const bar = () => document.querySelector(".floating-bar");
    expect(bar()).toHaveClass("floating-bar--shown");
    act(() => void vi.advanceTimersByTime(3000));
    expect(bar()).not.toHaveClass("floating-bar--shown");
    fireEvent.pointerMove(window, { clientY: 0 });
    fireEvent.click(button("Keep"));
    act(() => void vi.advanceTimersByTime(3000));
    expect(bar()).toHaveClass("floating-bar--shown");
    fireEvent.click(button("Leave full screen"));
    expect(bar()).toBeNull();
  });

  it("says that it ended, and connects again", async () => {
    const { backend, tell, user } = await open();
    await tell({ kind: "ended", value: sampleNote("lost") });
    const note = sampleNote("lost");
    expect(heading(note.title)).toBeVisible();
    await user.click(button(note.again ?? "no such button"));
    expect(backend.connect).toHaveBeenCalledTimes(2);
    expect(remoteScreen()).toBeVisible();
  });

  it("“Disconnect” shows the end at once, before the other device has said goodbye", async () => {
    const { backend, user } = await open();
    const ended = sampleNote("endedHere");
    // The core tells the news about the end much later, or never.
    backend.disconnect.mockResolvedValueOnce(ended);
    await user.click(button("Disconnect"));
    expect(backend.disconnect).toHaveBeenCalledOnce();
    expect(heading(ended.title)).toBeVisible();
    await user.click(button("Connect again"));
    expect(remoteScreen()).toBeVisible();
  });

  it("“Disconnect” just after the connection was lost changes nothing", async () => {
    const { backend, tell, user } = await open();
    let answer: (note: null) => void = () => undefined;
    backend.disconnect.mockImplementationOnce(() => new Promise((resolve) => (answer = resolve)));
    await user.click(button("Disconnect"));
    await tell({ kind: "ended", value: sampleNote("lost") });
    await act(async () => answer(null));
    expect(heading(sampleNote("lost").title)).toBeVisible();
  });
});
