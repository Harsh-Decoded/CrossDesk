import { act, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { SampleOptions } from "../../api/sampleBackend";
import type { Ask, FileRow } from "../../api/types";
import { renderPage } from "../../test/renderPage";
import { MainWindow } from "./MainWindow";

const open = (options?: SampleOptions) => renderPage(<MainWindow />, options);
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const heading = (name: string) => screen.getByRole("heading", { name });
const HEAR = "Hear what this computer plays";
const hearBox = () => screen.queryByRole("checkbox", { name: HEAR });
const hearSwitch = () => screen.queryByRole("switch", { name: HEAR });
const list = () => within(screen.getByRole("navigation", { name: "Devices" }));

describe("someone asks to connect", () => {
  afterEach(() => vi.restoreAllMocks());

  const SOMEONE: Ask = {
    id: "someone",
    title: "Till wants to connect",
    about: "Windows, 192.168.1.40",
    name: "Till",
    platform: "windows",
    code: "418 902",
    codeHint: "The same code is shown there.",
    rights: { hear: true, control: true, clipboard: true, files: false },
    canHear: true,
  };

  /** Lets time pass until the question accepts an answer. */
  const read = () => {
    const now = performance.now();
    vi.spyOn(performance, "now").mockReturnValue(now + 501);
  };

  it("a click that was meant for something else is no answer", async () => {
    const { backend, user } = await open({ overview: "asked" });
    const now = performance.now();
    vi.spyOn(performance, "now").mockReturnValue(now);
    await user.click(button("Allow"));
    await user.click(button("Decline"));
    screen.getByRole("dialog").dispatchEvent(new Event("cancel", { cancelable: true }));
    expect(backend.answerAsk).not.toHaveBeenCalled();
    expect(screen.getByRole("dialog")).toBeVisible();
  });

  it("shows who it is, from where, and the code", async () => {
    await open({ overview: "asked" });
    const dialog = within(screen.getByRole("dialog", { name: "Karim’s PC wants to connect" }));
    expect(dialog.getByText(/Windows/)).toHaveTextContent(/203\.0\.113\.131/);
    expect(dialog.getByText(/^\d{3} \d{3}$/)).toBeVisible();
  });

  it("does not let anyone in when Enter is pressed by accident", async () => {
    const { backend, user } = await open({ overview: "asked" });
    expect(heading("Karim’s PC wants to connect")).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(backend.answerAsk).not.toHaveBeenCalled();
  });

  it("does not let anyone in when Enter is pressed on a box", async () => {
    const { backend, user } = await open({ overview: "asked" });
    screen.getByRole("checkbox", { name: "Share the clipboard" }).focus();
    await user.keyboard("{Enter}");
    expect(backend.answerAsk).not.toHaveBeenCalled();
  });

  it("allows what is ticked", async () => {
    const { backend, user } = await open({ overview: "asked" });
    expect(screen.getByRole("checkbox", { name: "See this screen" })).toBeDisabled();
    expect(screen.getByRole("checkbox", { name: "Send and receive files" })).not.toBeChecked();
    await user.click(screen.getByRole("checkbox", { name: "Share the clipboard" }));
    await user.click(screen.getByRole("checkbox", { name: /without asking from now on/ }));
    read();
    await user.click(button("Allow"));
    expect(backend.answerAsk).toHaveBeenCalledWith(expect.any(String), {
      allow: true,
      rights: { hear: true, control: true, clipboard: false, files: false },
      always: true,
    });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("offers to hear this computer first, and the tick can be taken away", async () => {
    const { backend, user } = await open({ overview: "asked" });
    const names = screen.getAllByRole("checkbox").map((box) => box.closest("label")?.textContent);
    expect(names).toEqual([
      "See this screen",
      "Hear what this computer plays",
      "Use the mouse and keyboard",
      "Share the clipboard",
      "Send and receive files",
      "Let it in without asking from now on",
    ]);
    expect(hearBox()).toBeChecked();
    await user.click(screen.getByRole("checkbox", { name: HEAR }));
    read();
    await user.click(button("Allow"));
    expect(backend.answerAsk).toHaveBeenCalledWith(
      expect.any(String),
      expect.objectContaining({
        rights: { hear: false, control: true, clipboard: true, files: false },
      }),
    );
  });

  it("does not offer to hear this computer when that is not possible", async () => {
    const { backend, change, user } = await open();
    const rights = { ...SOMEONE.rights, hear: false };
    await change((now) => (now.ask = { ...SOMEONE, rights, canHear: false }));
    expect(hearBox()).not.toBeInTheDocument();
    read();
    await user.click(button("Allow"));
    expect(backend.answerAsk).toHaveBeenCalledWith("someone", {
      allow: true,
      rights,
      always: false,
    });
  });

  it("closing the question means no", async () => {
    const { backend } = await open({ overview: "asked" });
    read();
    screen.getByRole("dialog").dispatchEvent(new Event("cancel", { cancelable: true }));
    expect(backend.answerAsk).toHaveBeenCalledWith(
      expect.any(String),
      expect.objectContaining({ allow: false }),
    );
  });

  it("gives the keyboard back to the field that was being used", async () => {
    const { change, user } = await open();
    await user.click(button("Settings"));
    const name = screen.getByLabelText("Name shown to others");
    await user.click(name);
    await change((now) => (now.ask = SOMEONE));
    expect(heading("Till wants to connect")).toHaveFocus();
    read();
    await user.click(button("Decline"));
    expect(name).toHaveFocus();
  });

  it("the next question starts with its own boxes", async () => {
    const { change, user } = await open({ overview: "asked" });
    await user.click(screen.getByRole("checkbox", { name: /without asking from now on/ }));
    await change((now) => {
      if (now.ask) now.ask = { ...now.ask, id: "another", title: "Till wants to connect" };
    });
    expect(heading("Till wants to connect")).toBeVisible();
    expect(screen.getByRole("checkbox", { name: /without asking from now on/ })).not.toBeChecked();
  });
});

describe("people who are connected", () => {
  it("are always in the list, also on another page and while searching", async () => {
    const { user } = await open({ overview: "one" });
    await user.click(button("Settings"));
    await user.type(screen.getByLabelText("Connect to name, ID or address"), "meeting");
    expect(list().getByRole("heading", { name: "Connected now" })).toBeVisible();
    expect(button("End the session with Ana’s laptop")).toBeVisible();
  });

  it("are listed once, not again as a saved device", async () => {
    await open({ overview: "one" });
    expect(list().getAllByTitle("Ana’s laptop")).toHaveLength(1);
  });

  it("can be ended one by one, or all at once", async () => {
    const { backend, user } = await open({ overview: "two" });
    await user.click(button("End the session with Front desk PC"));
    expect(backend.endPerson).toHaveBeenCalledOnce();
    expect(screen.queryByRole("button", { name: "End all" })).not.toBeInTheDocument();
  });

  it("“End all” ends everyone", async () => {
    const { backend, user } = await open({ overview: "four" });
    await user.click(button("End all"));
    expect(backend.endEveryone).toHaveBeenCalledOnce();
    expect(screen.queryByRole("heading", { name: "Connected now" })).not.toBeInTheDocument();
  });

  it("can be allowed less while they are connected", async () => {
    const { backend, user } = await open({ overview: "one" });
    await user.click(list().getByTitle("Ana’s laptop"));
    expect(screen.getByText("Always, while connected")).toBeVisible();
    await user.click(screen.getByRole("switch", { name: "Share the clipboard" }));
    expect(backend.allowPerson).toHaveBeenCalledWith(expect.any(String), "clipboard", false);
  });

  it("can be stopped from hearing this computer", async () => {
    const { backend, user } = await open({ overview: "one" });
    await user.click(list().getByTitle("Ana’s laptop"));
    const [first] = screen.getAllByRole("switch");
    expect(first).toHaveAccessibleName(HEAR);
    expect(first).toBeChecked();
    await user.click(screen.getByRole("switch", { name: HEAR }));
    expect(backend.allowPerson).toHaveBeenCalledWith(expect.any(String), "hear", false);
    expect(hearSwitch()).not.toBeChecked();
  });

  it("have no switch for hearing when their app cannot do it", async () => {
    const { change, user } = await open({ overview: "one" });
    await change((now) => now.people.persons.forEach((person) => (person.canHear = false)));
    await user.click(list().getByTitle("Ana’s laptop"));
    expect(hearSwitch()).not.toBeInTheDocument();
    expect(screen.getAllByRole("switch")).toHaveLength(3);
  });

  it("cannot hear this computer while the settings switch that off for everyone", async () => {
    const { user } = await open({ overview: "one" });
    const shareTheSound = () => screen.getByRole("switch", { name: "Share the sound" });
    await user.click(button("Settings"));
    await user.click(shareTheSound());
    await user.click(list().getByTitle("Ana’s laptop"));
    expect(hearSwitch()).not.toBeChecked();
    await user.click(screen.getByRole("switch", { name: HEAR }));
    expect(screen.getByRole("alert")).toHaveTextContent("This is switched off in the settings");
    expect(hearSwitch()).not.toBeChecked();

    // Nobody gets it back by itself.
    await user.click(button("Settings"));
    await user.click(shareTheSound());
    await user.click(list().getByTitle("Ana’s laptop"));
    expect(hearSwitch()).not.toBeChecked();
    await user.click(screen.getByRole("switch", { name: HEAR }));
    expect(hearSwitch()).toBeChecked();
  });

  it("turn into a normal device page when they leave", async () => {
    const { user } = await open({ overview: "one" });
    await user.click(list().getByTitle("Ana’s laptop"));
    await user.click(button("End session"));
    expect(heading("Ana’s laptop")).toBeVisible();
    expect(button("Connect")).toBeVisible();
  });
});

describe("files with a connected person", () => {
  it("shows them moving without asking for everything again", async () => {
    const { backend, fileMoved, user } = await open({ overview: "files" });
    await user.click(list().getByTitle("Ana’s laptop"));
    const [file] = (await backend.getOverview()).files;
    const asked = backend.getOverview.mock.calls.length;
    await fileMoved({ ...(file as FileRow), percent: 90, note: "Nearly there" });
    expect(screen.getByText("Nearly there")).toBeVisible();
    expect(backend.getOverview).toHaveBeenCalledTimes(asked);
  });

  it("shows a paste only while it goes on", async () => {
    const { backend, fileMoved, user } = await open({ overview: "files" });
    await user.click(list().getByTitle("Ana’s laptop"));
    const [file] = (await backend.getOverview()).files;
    const paste = { ...(file as FileRow), id: "paste-1", name: "Plans and 2 more" };
    await fileMoved(paste);
    expect(screen.getByText("Plans and 2 more")).toBeVisible();
    await fileMoved({ ...paste, over: true });
    expect(screen.queryByText("Plans and 2 more")).not.toBeInTheDocument();
  });

  it("can be stopped", async () => {
    const { backend, user } = await open({ overview: "files" });
    await user.click(list().getByTitle("Ana’s laptop"));
    await user.click(button("Cancel"));
    expect(backend.stopFile).toHaveBeenCalledOnce();
    expect(screen.queryByText("site-photos.zip")).not.toBeInTheDocument();
  });

  it("says why a file could not be sent", async () => {
    const { backend, user } = await open({ overview: "files" });
    backend.sendFileToPerson.mockRejectedValue("The file could not be read.");
    await user.click(list().getByTitle("Ana’s laptop"));
    await user.click(button("Send a file…"));
    expect(screen.getByRole("alert")).toHaveTextContent("The file could not be read.");
  });

  it("ends a session, and sends another file, while a file is on its way", async () => {
    const { backend, user } = await open({ overview: "files" });
    backend.sendFileToPerson.mockImplementation(() => new Promise(() => undefined));
    await user.click(list().getByTitle("Ana’s laptop"));
    await user.click(button("Send a file…"));
    backend.pickFile.mockResolvedValueOnce("/home/sam/second.pdf");
    await user.click(button("Send a file…"));
    expect(backend.sendFileToPerson).toHaveBeenCalledTimes(2);
    await user.click(button("End session"));
    expect(backend.endPerson).toHaveBeenCalledOnce();
  });

  it("cannot be sent to someone who may not have files", async () => {
    const { change, user } = await open({ overview: "files" });
    await change((now) => now.people.persons.forEach((person) => (person.rights.files = false)));
    await user.click(list().getByTitle("Ana’s laptop"));
    expect(button("Send a file…")).toBeDisabled();
  });
});

describe("connecting to a device", () => {
  const field = () => screen.getByLabelText("Connect to name, ID or address");

  it("filters the list while typing, also by address", async () => {
    const { user } = await open();
    await user.type(field(), "192.168.1.31");
    expect(list().getByTitle("Front desk PC")).toBeVisible();
    expect(list().queryByTitle("Meeting room")).not.toBeInTheDocument();
  });

  it("connects to what was typed, and empties the field", async () => {
    const { backend, user } = await open();
    await user.type(field(), " 10.0.0.7 {Enter}");
    expect(backend.openSession).toHaveBeenCalledWith("10.0.0.7");
    expect(field()).toHaveValue("");
  });

  it("a double click on “Connect” and Enter twice open one connection", async () => {
    const { backend, user } = await open();
    backend.openSession.mockImplementation(() => new Promise(() => undefined));
    await user.type(field(), "10.0.0.7{Enter}{Enter}");
    expect(backend.openSession).toHaveBeenCalledOnce();
    await user.clear(field());
    await user.click(list().getByTitle("Ana’s laptop"));
    await user.dblClick(within(screen.getByRole("main")).getByRole("button", { name: "Connect" }));
    expect(backend.openSession).toHaveBeenCalledTimes(2);
  });

  it("opens a second device while the window of the first one is still opening", async () => {
    const { backend, user } = await open();
    backend.openSession.mockImplementation(() => new Promise(() => undefined));
    await user.dblClick(list().getByTitle("Front desk PC"));
    await user.dblClick(list().getByTitle("Meeting room"));
    expect(backend.openSession).toHaveBeenCalledTimes(2);
  });

  it("does nothing on Enter in an empty field", async () => {
    const { backend, user } = await open();
    await user.type(field(), " {Enter}");
    expect(backend.openSession).not.toHaveBeenCalled();
  });

  it("says why it did not work, until something else is typed", async () => {
    const { backend, user } = await open();
    backend.openSession.mockRejectedValueOnce("No device has this ID.");
    await user.type(field(), "ABCD{Enter}");
    expect(screen.getByRole("alert")).toHaveTextContent("No device has this ID.");
    expect(field()).toHaveValue("ABCD");
    await user.type(field(), "E");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("lets the person choose when several devices have the name", async () => {
    const { backend, user } = await open();
    const { devices } = await backend.getOverview();
    const [first, second] = devices.saved.map((device) => device.id) as [string, string];
    backend.openSession.mockResolvedValueOnce({ kind: "several", value: [first, second] });
    await user.type(field(), "office{Enter}");
    expect(list().getByTitle("Ana’s laptop")).toBeVisible();
    expect(list().getByTitle("Home office")).toBeVisible();
    expect(list().queryByTitle("Meeting room")).not.toBeInTheDocument();
    await user.click(list().getByTitle("Home office"));
    expect(list().getByTitle("Ana’s laptop")).toBeVisible();
    expect(list().queryByTitle("Meeting room")).not.toBeInTheDocument();
    await user.clear(field());
    expect(list().getByTitle("Meeting room")).toBeVisible();
  });

  it("keeps the list as it is on a click, so a double click stays on the same row", async () => {
    const { backend, user } = await open();
    const { devices } = await backend.getOverview();
    const room = devices.near.find((device) => device.name === "Meeting room");
    const secondRow = () => {
      const [, second] = list().getAllByRole("listitem");
      return within(second as HTMLElement).getByRole("button");
    };
    await user.type(field(), "e");
    expect(secondRow()).toHaveAttribute("title", "Meeting room");
    await user.click(secondRow());
    // Again at the same place, whatever is there now.
    await user.dblClick(secondRow());
    expect(backend.openSession).toHaveBeenCalledExactlyOnceWith(room?.id);
  });

  it("opens the page of a found device beside the list, and keeps what was typed", async () => {
    const { user } = await open();
    await user.type(field(), "meeting");
    await user.click(list().getByTitle("Meeting room"));
    expect(heading("Meeting room")).toBeVisible();
    expect(field()).toHaveValue("meeting");
    expect(list().queryByTitle("Front desk PC")).not.toBeInTheDocument();
    await user.click(button("Settings"));
    expect(field()).toHaveValue("meeting");
  });

  it("empties the field when a connection is opened from the page of the device", async () => {
    const { user } = await open();
    await user.type(field(), "meeting");
    await user.click(list().getByTitle("Meeting room"));
    await user.click(within(screen.getByRole("main")).getByRole("button", { name: "Connect" }));
    expect(field()).toHaveValue("");
    expect(list().getByTitle("Front desk PC")).toBeVisible();
  });

  it("connects from the page of a device, and with a double click", async () => {
    const { backend, user } = await open();
    await user.click(list().getByTitle("Front desk PC"));
    await user.click(button("Connect"));
    await user.dblClick(list().getByTitle("Meeting room"));
    expect(backend.openSession).toHaveBeenCalledTimes(2);
  });
});

describe("who can connect", () => {
  const choice = () => screen.getByRole("combobox", { name: "Who can connect" });

  it("changes at once when no password is needed", async () => {
    const { backend, user } = await open();
    await user.selectOptions(choice(), "nobody");
    expect(backend.setAccess).toHaveBeenCalledWith("nobody");
    expect(choice()).toHaveValue("nobody");
  });

  it.each([
    { picks: ["nobody", "ask", "nobody"], saved: [["nobody"]] },
    { picks: ["nobody", "ask"], saved: [["nobody"], ["ask"]] },
  ])("the last of $picks counts while the first is still saved", async ({ picks, saved }) => {
    const { backend, user } = await open();
    let firstIsSaved = () => {};
    const saving = new Promise<void>((resolve) => (firstIsSaved = resolve));
    backend.setAccess.mockImplementationOnce(() => saving);
    for (const pick of picks) await user.selectOptions(choice(), pick);
    expect(choice()).toHaveValue(picks.at(-1));
    expect(backend.setAccess).toHaveBeenCalledOnce();
    await act(async () => firstIsSaved());
    expect(backend.setAccess.mock.calls).toEqual(saved);
  });

  it("asks for a password first, and changes nothing when that is cancelled", async () => {
    const { backend, user } = await open();
    await user.selectOptions(choice(), "onlyPassword");
    expect(screen.getByRole("dialog", { name: "Password for this computer" })).toBeVisible();
    await user.click(button("Cancel"));
    expect(backend.setAccess).not.toHaveBeenCalled();
    expect(choice()).toHaveValue("ask");
  });

  it("saves the password together with the choice", async () => {
    const { backend, user } = await open();
    await user.selectOptions(choice(), "askOrPassword");
    await user.type(screen.getByLabelText("New password"), "correct horse");
    await user.type(screen.getByLabelText("The same again"), "correct horse{Enter}");
    expect(backend.setAccess).toHaveBeenCalledWith("askOrPassword", {
      password: "correct horse",
      rights: { hear: true, control: true, clipboard: true, files: false },
    });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(choice()).toHaveValue("askOrPassword");
  });

  it("a new password lets others hear, unless the tick is taken away", async () => {
    const { backend, user } = await open();
    await user.selectOptions(choice(), "onlyPassword");
    expect(hearBox()).toBeChecked();
    await user.click(screen.getByRole("checkbox", { name: HEAR }));
    await user.type(screen.getByLabelText("New password"), "correct horse");
    await user.type(screen.getByLabelText("The same again"), "correct horse{Enter}");
    expect(backend.setAccess).toHaveBeenCalledWith("onlyPassword", {
      password: "correct horse",
      rights: { hear: false, control: true, clipboard: true, files: false },
    });
  });

  it("a new password has no tick for hearing while the sound is not shared", async () => {
    const { change, user } = await open();
    await change((now) => (now.settings.shareSound = false));
    await user.selectOptions(choice(), "onlyPassword");
    expect(hearBox()).not.toBeInTheDocument();
  });

  it("keeps the dialog open when the password is not good", async () => {
    const { backend, user } = await open();
    await user.selectOptions(choice(), "onlyPassword");
    await user.type(screen.getByLabelText("New password"), "correct horse");
    await user.type(screen.getByLabelText("The same again"), "another horse{Enter}");
    expect(screen.getByRole("alert")).toHaveTextContent("The two passwords are not the same.");
    expect(backend.setAccess).not.toHaveBeenCalled();
  });

  it("offers connecting before anyone signs in only where that works", async () => {
    const { backend, user } = await open({ platform: "windows" });
    await user.selectOptions(choice(), "onlyPassword");
    await user.type(screen.getByLabelText("New password"), "correct horse");
    await user.type(screen.getByLabelText("The same again"), "correct horse");
    await user.click(screen.getByRole("checkbox", { name: /before anyone signs in/ }));
    await user.click(button("Save password"));
    expect(backend.changeSetting).toHaveBeenCalledWith({ kind: "signInAccess", value: true });
  });

  it("goes back and says why when it cannot be saved", async () => {
    const { backend, user } = await open();
    backend.setAccess.mockRejectedValueOnce("This could not be saved.");
    await user.selectOptions(choice(), "nobody");
    expect(await screen.findByRole("alert")).toHaveTextContent("This could not be saved.");
    expect(choice()).toHaveValue("ask");
  });

  it("says what happens to everyone while no device is trusted", async () => {
    const { change, user } = await open();
    await change(({ devices }) => {
      devices.trusted = [];
      devices.noneTrusted = "Everyone needs the password";
    });
    await user.click(button("Show"));
    expect(screen.getByText("Everyone needs the password")).toBeVisible();
  });

  it("does not say that trusted devices connect while nobody can", async () => {
    const { change, user } = await open();
    await user.click(button("Show"));
    const promise = "These devices connect also when nobody is here";
    expect(screen.getByText(promise)).toBeVisible();
    await change(({ access, devices }) => {
      access.choice = "nobody";
      devices.noneTrusted = "Nobody can connect";
    });
    expect(screen.queryByText(promise)).toBeNull();
    expect(screen.getByText("Nobody can connect")).toBeVisible();
  });

  it("a trusted device can be made to ask again", async () => {
    const { backend, user } = await open();
    await user.click(button("Show"));
    await user.click(button("Make Home office ask"));
    expect(backend.makeAsk).toHaveBeenCalledOnce();
    expect(screen.queryByText(/Home office/, { selector: ".row p" })).not.toBeInTheDocument();
  });
});

describe("pages and the keyboard", () => {
  it.each([
    { press: "Show", from: "self", title: "Let in without asking" },
    { press: "All activity", from: "self", title: "Activity" },
  ])("“$press” leads to the title of the page", async ({ press, title }) => {
    const { user } = await open();
    await user.click(button(press));
    await waitFor(() => expect(heading(title)).toHaveFocus());
    await user.click(button("Back to this computer"));
    await waitFor(() => expect(heading("Studio workstation")).toHaveFocus());
  });

  it("the end of a session leads to the title too", async () => {
    const { user } = await open({ overview: "one" });
    await user.click(list().getByTitle("Ana’s laptop"));
    await user.click(button("End session"));
    await waitFor(() => expect(heading("Ana’s laptop")).toHaveFocus());
  });

  it("a click in the list leaves it there", async () => {
    const { user } = await open();
    await user.click(list().getByTitle("Warehouse till"));
    expect(list().getByRole("button", { name: /Warehouse till/ })).toHaveFocus();
  });

  it("“Check now” keeps it while the update server is asked", async () => {
    const { backend, user } = await open();
    await user.click(button("Settings"));
    let answer: () => void = () => undefined;
    backend.checkForUpdate.mockImplementationOnce(
      () => new Promise((resolve) => (answer = resolve)),
    );
    await user.click(button("Check now"));
    // In a browser a disabled button would lose it.
    expect(button("Checking…")).toBeEnabled();
    expect(button("Checking…")).toHaveAttribute("aria-disabled", "true");
    await user.click(button("Checking…"));
    expect(backend.checkForUpdate).toHaveBeenCalledOnce();
    await act(async () => answer());
    expect(button("Check now")).toHaveFocus();
  });

  it("each page starts at its top", async () => {
    const { user } = await open();
    await user.click(button("Settings"));
    const page = screen.getByRole("main");
    page.scrollTop = 200;
    await user.click(list().getByTitle("Studio workstation"));
    expect(screen.getByRole("main").scrollTop).toBe(0);
  });

  it("a page that only shows news stays where it is", async () => {
    const { change } = await open({ overview: "one" });
    const page = screen.getByRole("main");
    page.scrollTop = 200;
    await change((now) => (now.people.persons = []));
    expect(screen.getByRole("main").scrollTop).toBe(200);
  });
});

describe("forgetting a device", () => {
  it("asks first, and then shows this computer", async () => {
    const { backend, user } = await open();
    await user.click(list().getByTitle("Warehouse till"));
    await user.click(button("Forget this device…"));
    expect(heading("Forget Warehouse till?")).toHaveFocus();
    await user.click(button("Forget"));
    expect(backend.forgetDevice).toHaveBeenCalledOnce();
    expect(list().queryByTitle("Warehouse till")).not.toBeInTheDocument();
    expect(heading("Studio workstation")).toBeVisible();
  });
});

describe("settings", () => {
  it("saves a name when the person leaves the field, and Escape undoes it", async () => {
    const { backend, user } = await open();
    await user.click(button("Settings"));
    const name = screen.getByLabelText("Name shown to others");
    await user.type(name, " 2{Escape}");
    expect(name).toHaveValue("Studio workstation");
    await user.type(name, " 2{Enter}");
    expect(backend.changeSetting).toHaveBeenCalledExactlyOnceWith({
      kind: "deviceName",
      value: "Studio workstation 2",
    });
    expect(name).toHaveValue("Studio workstation 2");
  });

  it("goes back and says why when a value is refused", async () => {
    const { backend, user } = await open();
    await user.click(button("Settings"));
    backend.changeSetting.mockRejectedValueOnce("A port is a number from 1024 to 65535.");
    const port = screen.getByLabelText("Port");
    await user.clear(port);
    await user.type(port, "80{Enter}");
    expect(await screen.findByRole("alert")).toHaveTextContent("A port is a number");
    await waitFor(() => expect(port).toHaveValue("46464"));
  });

  it("says beside the right setting why it could not be saved", async () => {
    const { backend, user } = await open();
    await user.click(button("Settings"));
    let refuse: (why: string) => void = () => undefined;
    backend.changeSetting.mockImplementationOnce(
      () => new Promise((_, reject) => (refuse = reject)),
    );
    await user.type(screen.getByLabelText("Name shown to others"), " 2");
    // Leaving the field saves the name, and the click changes the next setting meanwhile.
    await user.click(screen.getByRole("switch", { name: "Send and receive files" }));
    await act(async () => refuse("Use another name."));
    const row = (control: HTMLElement) => control.closest(".row") as HTMLElement;
    const nameRow = row(screen.getByLabelText("Name shown to others"));
    expect(within(nameRow).getByRole("alert")).toHaveTextContent("Use another name.");
    expect(screen.getAllByRole("alert")).toHaveLength(1);
    expect(screen.getByRole("switch", { name: "Send and receive files" })).not.toBeChecked();
  });

  it("shares the sound or not, and says what others hear then", async () => {
    const { backend, user } = await open();
    await user.click(button("Settings"));
    const sharing = within(screen.getByRole("region", { name: "Sharing" }));
    const [first] = sharing.getAllByRole("switch");
    expect(first).toHaveAccessibleName("Share the sound");
    expect(first).toBeChecked();
    expect(sharing.getByText(/also when it is muted\. Never the microphone\./)).toBeVisible();
    await user.click(sharing.getByRole("switch", { name: "Share the sound" }));
    expect(backend.changeSetting).toHaveBeenCalledWith({ kind: "shareSound", value: false });
    expect(first).not.toBeChecked();
  });

  it("does not offer to share the sound in an app that only connects to others", async () => {
    const { user } = await open({ look: { canBeSeen: false } });
    await user.click(button("Settings"));
    expect(screen.queryByRole("switch", { name: "Share the sound" })).not.toBeInTheDocument();
  });

  it("says why no folder can be chosen", async () => {
    const { backend, user } = await open();
    await user.click(button("Settings"));
    backend.pickFolder.mockRejectedValueOnce("The folders could not be shown.");
    await user.click(button("Choose…"));
    expect(screen.getByRole("alert")).toHaveTextContent("The folders could not be shown.");
    expect(backend.changeSetting).not.toHaveBeenCalled();
  });

  it("installs an update only when asked to", async () => {
    const { backend, user } = await open({ update: { kind: "ready", value: "1.4.0" } });
    await user.click(button("Update ready"));
    expect(screen.getByText("Version 1.4.0 is ready")).toBeVisible();
    expect(backend.installUpdate).not.toHaveBeenCalled();
    await user.click(button("Install and restart"));
    expect(backend.installUpdate).toHaveBeenCalledOnce();
  });

  const updates = () => within(screen.getByRole("region", { name: "Updates" }));

  it("says that the app is up to date only after the update server said so", async () => {
    const { user } = await open({ update: { kind: "unknown" } });
    await user.click(button("Settings"));
    expect(updates().getByText("CrossDesk 1.3.2")).toBeVisible();
    await user.click(button("Check now"));
    expect(updates().getByText("CrossDesk 1.3.2 is up to date")).toBeVisible();
  });

  it("does not say that the app is up to date when the update server does not answer", async () => {
    const { backend, user } = await open({ update: { kind: "unknown" } });
    await user.click(button("Settings"));
    backend.checkForUpdate.mockRejectedValueOnce("The update server did not answer.");
    await user.click(button("Check now"));
    expect(updates().getByRole("alert")).toHaveTextContent("The update server did not answer.");
    expect(updates().getByText("CrossDesk 1.3.2")).toBeVisible();
    expect(updates().queryByText(/up to date/)).not.toBeInTheDocument();
  });

  it("offers an update that was found, and shows it in the list at once", async () => {
    const { backend, user } = await open();
    const now = await backend.getOverview();
    backend.checkForUpdate.mockImplementationOnce(async () => {
      backend.getOverview.mockResolvedValue({ ...now, update: { kind: "ready", value: "1.4.0" } });
    });
    await user.click(button("Settings"));
    await user.click(button("Check now"));
    expect(button("Install and restart")).toBeVisible();
    expect(button("Update ready")).toBeVisible();
  });

  it("always names the maker of the video codec", async () => {
    const { user } = await open({ brand: "fennick" });
    await user.click(button("Settings"));
    expect(screen.getByText("OpenH264 Video Codec provided by Cisco Systems, Inc.")).toBeVisible();
  });
});

describe("activity", () => {
  it("shows one kind at a time", async () => {
    const { user } = await open();
    await user.click(button("All activity"));
    const rows = () => within(screen.getByRole("table")).getAllByRole("row").length;
    const everything = rows();
    await user.click(screen.getByRole("button", { name: "Failed sign-ins", pressed: false }));
    expect(rows()).toBeLessThan(everything);
    expect(screen.getByRole("button", { name: "Failed sign-ins", pressed: true })).toBeVisible();
  });
});

describe("a company’s own app", () => {
  it("shows its name and its help line", async () => {
    const { backend } = await open({ brand: "oakfen" });
    const { look } = await backend.getStart();
    expect(look.company).not.toBe("CrossDesk");
    expect(screen.getByText(look.help ?? "no help line")).toBeVisible();
    expect(screen.queryByText(/CrossDesk/)).not.toBeInTheDocument();
  });

  it("copies the ID, and says so in place", async () => {
    const { user } = await open();
    const write = vi.spyOn(navigator.clipboard, "writeText");
    await user.click(button(/^Copy ?your ID$/));
    expect(write).toHaveBeenCalledWith(expect.stringMatching(/^[A-Z0-9]{4}(-[A-Z0-9]{4}){2}$/));
    expect(button(/^Copied ?your ID$/)).toBeVisible();
  });

  it("says so when the ID could not be copied, until it worked", async () => {
    const { user } = await open();
    const refused = new DOMException("The clipboard is busy.", "NotAllowedError");
    vi.spyOn(navigator.clipboard, "writeText").mockRejectedValueOnce(refused);
    await user.click(button(/^Copy ?your ID$/));
    expect(screen.getByRole("alert")).toHaveTextContent("This could not be copied. Try again.");
    await user.click(button(/^Copy ?your ID$/));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(button(/^Copied ?your ID$/)).toBeVisible();
  });
});
