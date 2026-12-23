import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { createSampleCore, sampleNote, type SampleOptions } from "../../api/sampleBackend";
import type { Attempt, FileRow, Rights, SessionNews } from "../../api/types";
import { renderPage } from "../../test/renderPage";
import { SessionWindow } from "./SessionWindow";

const open = (options?: SampleOptions) => renderPage(<SessionWindow />, options);
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const heading = (name: string | RegExp) => screen.getByRole("heading", { name });
const remoteScreen = () => screen.getByLabelText(/^The screen of/);
const tools = () => within(screen.getByRole("toolbar", { name: "Session tools" }));

const ALL: Rights = { hear: true, control: true, clipboard: true, files: true };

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

  it.each(["needsPassword", "wrongPassword"])(
    "the password can be typed at once when only that helps (%s)",
    async (note) => {
      const { user } = await open({ note });
      const field = () => screen.getByLabelText("Password of Front desk PC");
      expect(field()).toHaveFocus();
      await user.keyboard("wrong{Enter}");
      expect(field()).toHaveFocus();
      expect(field()).toHaveValue("");
    },
  );

  it.each(["waiting", "noAnswer"])("nobody is led to the password otherwise (%s)", async (note) => {
    await open({ note });
    expect(screen.getByLabelText("Password of Front desk PC")).not.toHaveFocus();
  });

  it("a new message has the focus when the button that led to it is gone", async () => {
    const { backend, user } = await open({ note: "noAnswer" });
    backend.connect.mockImplementationOnce(() => new Promise(() => undefined));
    await user.click(button("Ask again"));
    await waitFor(() => expect(heading("Connecting to Front desk PC")).toHaveFocus());
  });

  it("asks again", async () => {
    const { backend, user } = await open({ note: "noAnswer" });
    await user.click(button("Ask again"));
    expect(backend.connect).toHaveBeenCalledTimes(2);
    expect(backend.connect.mock.calls[1]?.[0]).toBeNull();
  });

  it("shows its message again when another window asks the device already", async () => {
    const { backend, user } = await open({ note: "noAnswer" });
    backend.connect.mockResolvedValueOnce({ kind: "cancelled" });
    await user.click(button("Ask again"));
    await waitFor(() => expect(heading(sampleNote("noAnswer").title)).toBeVisible());
    expect(button("Ask again")).toBeVisible();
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
      onNews({ kind: "rights", value: { ...ALL, control: false } });
      return other.connect(password, decode, onNews, onPicture);
    });
    await user.click(button("Ask again"));
    expect(tools().getByText("Only watching")).toBeVisible();
  });
});

describe("a session that starts while a password is typed", () => {
  const field = () => screen.getByLabelText("Password of Front desk PC");
  const hint = () => screen.queryByRole("button", { name: "Click the picture to type there" });

  /** Someone is asked there, and says yes when the test calls `allow`. */
  async function openWaiting() {
    const page = await open({ note: "noAnswer" });
    const { backend: other } = createSampleCore();
    let allow: () => void = () => undefined;
    page.backend.connect.mockImplementationOnce(async (...request) => {
      request[2]({ kind: "waiting", value: sampleNote("waiting") });
      await new Promise<void>((resolve) => (allow = resolve));
      return other.connect(...request);
    });
    await page.user.click(button("Ask again"));
    return { ...page, allow: () => act(async () => allow()) };
  }

  it("the rest of the password does not go to the other device", async () => {
    const { allow, backend, user } = await openWaiting();
    await user.type(field(), "corr");
    await allow();
    await user.keyboard("ect{Enter}");
    expect(remoteScreen()).not.toHaveFocus();
    expect(backend.sendInput).not.toHaveBeenCalled();
    expect(hint()).toBeVisible();
    await user.click(remoteScreen());
    expect(remoteScreen()).toHaveFocus();
    expect(hint()).not.toBeInTheDocument();
    await user.keyboard("a");
    expect(backend.sendInput).toHaveBeenCalledTimes(2);
  });

  it("nor when the field has text but not the focus, or the focus but no text", async () => {
    const first = await openWaiting();
    await first.user.type(field(), "corr");
    field().blur();
    await first.allow();
    expect(remoteScreen()).not.toHaveFocus();
    cleanup();

    const second = await openWaiting();
    await second.user.click(field());
    await second.allow();
    expect(remoteScreen()).not.toHaveFocus();
  });

  it("nor when Tab and Enter send the password", async () => {
    const { allow, backend, user } = await openWaiting();
    await user.type(field(), "correct");
    await allow();
    await user.keyboard("{Tab}{Enter}");
    expect(backend.sendInput).not.toHaveBeenCalled();
    expect(remoteScreen()).not.toHaveFocus();
  });

  it("what comes and goes meanwhile does not give the keyboard to the other device", async () => {
    const { allow, fileMoved, tell, user } = await openWaiting();
    await user.type(field(), "corr");
    await allow();
    await fileMoved(FILE);
    await tell({ kind: "rights", value: { ...ALL, clipboard: false } });
    await user.click(button("Full screen"));
    expect(remoteScreen()).not.toHaveFocus();
  });

  it("the picture can be reached with the keyboard alone", async () => {
    const { allow, user } = await openWaiting();
    await user.type(field(), "corr");
    await allow();
    hint()?.focus();
    await user.keyboard("{Enter}");
    expect(remoteScreen()).toHaveFocus();
  });

  it("a password that was sent leaves the keyboard to the other device", async () => {
    const { backend, user } = await openWaiting();
    const { backend: other } = createSampleCore();
    backend.connect.mockImplementationOnce((...request) => other.connect(...request));
    await user.type(field(), "correct horse{Enter>}");
    expect(remoteScreen()).toHaveFocus();
    await user.keyboard("{/Enter}");
    expect(backend.sendInput).not.toHaveBeenCalled();
  });

  it("nobody who only waits has to click first", async () => {
    const { allow } = await openWaiting();
    await allow();
    expect(remoteScreen()).toHaveFocus();
    expect(hint()).not.toBeInTheDocument();
  });
});

describe("the sound of the other device", () => {
  const WHY = "Front desk PC has no sound output";
  const sound = () => tools().queryByRole("button", { name: "Sound" });
  const noSound = () => tools().queryByText("No sound");

  it("is on at first, and can be switched off and on", async () => {
    const { backend, user } = await open();
    expect(sound()).toHaveAttribute("aria-pressed", "true");
    await user.click(button("Sound"));
    expect(backend.hearSound).toHaveBeenLastCalledWith(false);
    expect(sound()).toHaveAttribute("aria-pressed", "false");
    await user.click(button("Sound"));
    expect(backend.hearSound).toHaveBeenLastCalledWith(true);
    expect(sound()).toHaveAttribute("aria-pressed", "true");
    expect(remoteScreen()).toHaveFocus();
  });

  it("is offered only to those who may hear it, also if they only watch", async () => {
    const { tell } = await open({ remote: "watching" });
    expect(sound()).not.toBeInTheDocument();
    const onlyWatches = { control: false, clipboard: false, files: false };
    await tell({ kind: "rights", value: { ...onlyWatches, hear: true } });
    expect(tools().getByText("Only watching")).toBeVisible();
    expect(sound()).toBeVisible();
  });

  it("“No sound” stands in its place and says why, until there is some again", async () => {
    const { tell } = await open();
    await tell({ kind: "noSound", value: WHY });
    expect(sound()).not.toBeInTheDocument();
    expect(noSound()).toHaveAttribute("title", WHY);
    expect(tools().getByRole("status")).toHaveTextContent(`No sound: ${WHY}`);
    await tell({ kind: "noSound", value: null });
    expect(noSound()).not.toBeInTheDocument();
    expect(sound()).toHaveAttribute("aria-pressed", "true");
  });

  it("a reason that arrives before the session has started still counts", async () => {
    await open({ isSilent: true });
    expect(noSound()).toHaveAttribute("title", WHY);
  });

  it("whoever switched it off is not told that there is none", async () => {
    const { tell, user } = await open();
    await user.click(button("Sound"));
    // It was on its way already.
    await tell({ kind: "noSound", value: WHY });
    expect(noSound()).not.toBeInTheDocument();
    expect(sound()).toHaveAttribute("aria-pressed", "false");
  });

  it("goes when it may not be heard any more, and comes back as it was", async () => {
    const { tell, user } = await open();
    await user.click(button("Sound"));
    await tell({ kind: "rights", value: { ...ALL, hear: false } });
    expect(sound()).not.toBeInTheDocument();
    await tell({ kind: "rights", value: ALL });
    expect(sound()).toHaveAttribute("aria-pressed", "false");
  });

  it("“No sound” goes too when it may not be heard any more", async () => {
    const { tell } = await open();
    await tell({ kind: "noSound", value: WHY });
    await tell({ kind: "rights", value: { ...ALL, hear: false } });
    expect(noSound()).not.toBeInTheDocument();
    expect(sound()).not.toBeInTheDocument();
  });

  it("the keyboard is not lost when “Sound” had it and turns into “No sound”", async () => {
    const { tell } = await open();
    button("Sound").focus();
    await tell({ kind: "noSound", value: WHY });
    expect(remoteScreen()).toHaveFocus();
  });

  it("the next session starts with the sound on, and without the old reason", async () => {
    const { tell, user } = await open();
    await user.click(button("Sound"));
    await tell({ kind: "noSound", value: WHY });
    await tell({ kind: "ended", value: sampleNote("lost") });
    await user.click(button(sampleNote("lost").again ?? "no such button"));
    expect(noSound()).not.toBeInTheDocument();
    expect(sound()).toHaveAttribute("aria-pressed", "true");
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
    await tell({ kind: "rights", value: { ...ALL, control: false, clipboard: false } });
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

  it.each(["Minimise", "Maximise"])(
    "“%s” leaves the keyboard with the other device",
    async (name) => {
      const { user } = await open();
      await user.click(button(name));
      expect(remoteScreen()).toHaveFocus();
    },
  );

  it("a click between the tools leaves the keyboard with the other device", async () => {
    const { user } = await open();
    await user.click(screen.getByText("Code 418 902"));
    await user.click(screen.getByRole("toolbar", { name: "Session tools" }));
    expect(remoteScreen()).toHaveFocus();
    await user.click(button("Full screen"));
    await user.click(screen.getByText("Code 418 902"));
    expect(remoteScreen()).toHaveFocus();
  });

  it("a click beside a small picture leaves the keyboard with the other device", async () => {
    const { user } = await open();
    await user.click(button("View"));
    await user.click(screen.getByRole("menuitemradio", { name: "Original size" }));
    await user.click(remoteScreen().parentElement as HTMLElement);
    expect(remoteScreen()).toHaveFocus();
  });

  it("the keyboard goes back when control is taken away while the menu of keys is open", async () => {
    const { tell, user } = await open();
    await user.click(button("Keys"));
    await tell({ kind: "rights", value: { ...ALL, control: false } });
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(remoteScreen()).toHaveFocus();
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

  it("hides the other mouse pointer and shows it again", async () => {
    const { backend, user } = await open();
    const choice = (name: string) => {
      const group = within(screen.getByRole("group", { name: "Other mouse pointer" }));
      return group.getByRole("menuitemradio", { name });
    };
    await user.click(button("View"));
    expect(choice("Show")).toBeChecked();
    await user.click(choice("Hide"));
    expect(backend.showPointer).toHaveBeenLastCalledWith(false);
    await user.click(button("View"));
    expect(choice("Hide")).toBeChecked();
    expect(choice("Show")).not.toBeChecked();
    await user.click(choice("Show"));
    expect(backend.showPointer).toHaveBeenLastCalledWith(true);
  });

  it.each(["watching", "phone"])("does not offer to hide a mouse pointer (%s)", async (remote) => {
    const { user } = await open({ remote });
    await user.click(button("View"));
    expect(screen.getByRole("group", { name: "Quality" })).toBeVisible();
    expect(screen.queryByRole("group", { name: "Other mouse pointer" })).not.toBeInTheDocument();
  });

  it("offers no pointer to hide once control is taken away", async () => {
    const { tell, user } = await open();
    await tell({
      kind: "rights",
      value: { hear: true, control: false, clipboard: true, files: true },
    });
    await user.click(button("View"));
    expect(screen.queryByRole("group", { name: "Other mouse pointer" })).not.toBeInTheDocument();
  });

  it("keeps the keyboard in the menu when the chosen entry disappears", async () => {
    const { backend, tell, user } = await open();
    await user.click(button("View"));
    await user.keyboard("{End}");
    expect(screen.getByRole("menuitemradio", { name: "Hide" })).toHaveFocus();
    await tell({
      kind: "rights",
      value: { hear: true, control: false, clipboard: true, files: true },
    });
    expect(screen.getByRole("menuitemradio", { name: "Fit to window" })).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(backend.sendInput).not.toHaveBeenCalled();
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

  it("lines of files keep their place, and a finished paste goes away by itself", async () => {
    const { fileMoved } = await open();
    const paste = { ...FILE, id: "paste-1", name: "Plans and 2 more" };
    const names = () =>
      screen.getAllByRole("progressbar").map((bar) => bar.getAttribute("aria-label"));
    await fileMoved(FILE);
    await fileMoved(paste);
    const before = names();
    expect(before).toHaveLength(2);
    await fileMoved({ ...FILE, percent: 41 });
    expect(names()).toEqual(before);
    await fileMoved({ ...paste, percent: 100, busy: false, over: true });
    expect(screen.queryByText("Plans and 2 more")).not.toBeInTheDocument();
    expect(screen.getByText("floor-plan.pdf")).toBeVisible();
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

  it("in full screen the tools stay while a menu of them is open", async () => {
    await open();
    vi.useFakeTimers();
    fireEvent.click(button("Full screen"));
    const bar = () => document.querySelector(".floating-bar");
    fireEvent.click(button("View"));
    act(() => void vi.advanceTimersByTime(10_000));
    expect(bar()).toHaveClass("floating-bar--shown");
    expect(screen.getByRole("menu")).toBeVisible();
    fireEvent.click(screen.getByRole("menuitemradio", { name: "Sharp text" }));
    expect(remoteScreen()).toHaveFocus();
    act(() => void vi.advanceTimersByTime(3000));
    expect(bar()).not.toHaveClass("floating-bar--shown");
  });

  it("the line about a file that cannot be sent can be closed", async () => {
    const { backend, user } = await open();
    backend.sendFileToDevice.mockRejectedValueOnce("This file cannot be opened.");
    await user.click(button("Send a file"));
    const files = within(screen.getByRole("status", { name: "Files" }));
    expect(files.getByText("This file cannot be opened.")).toBeVisible();
    files.getByText("Close").focus();
    await user.keyboard("{Enter}");
    expect(screen.queryByText("This file cannot be opened.")).not.toBeInTheDocument();
    expect(remoteScreen()).toHaveFocus();
  });

  it("the line of a file that was saved can be closed too", async () => {
    const { backend, fileMoved, user } = await open();
    await fileMoved({ ...FILE, busy: false, action: "show", actionLabel: "Show" });
    const files = within(screen.getByRole("status", { name: "Files" }));
    await user.click(files.getByText("Close"));
    expect(backend.closeFile).toHaveBeenCalledWith("file-1");
    expect(screen.queryByText("floor-plan.pdf")).not.toBeInTheDocument();
  });

  it("says that it ended, and connects again", async () => {
    const { backend, tell, user } = await open();
    await tell({ kind: "ended", value: sampleNote("lost") });
    expect(heading(sampleNote("lost").title)).toHaveFocus();
    const note = sampleNote("lost");
    expect(heading(note.title)).toBeVisible();
    await user.click(button(note.again ?? "no such button"));
    expect(backend.connect).toHaveBeenCalledTimes(2);
    expect(remoteScreen()).toBeVisible();
  });

  it("“Disconnect” ends the session, and the window can connect again", async () => {
    const { backend, user } = await open();
    await user.click(button("Disconnect"));
    expect(backend.disconnect).toHaveBeenCalledOnce();
    expect(heading(sampleNote("endedHere").title)).toBeVisible();
    await user.click(button("Connect again"));
    expect(remoteScreen()).toBeVisible();
  });
});
