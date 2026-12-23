import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import { Dialog } from "./Dialog";

function showDialog(onCancel: () => void = () => undefined) {
  render(
    <Dialog title="Forget Studio?" text="It leaves your devices." onCancel={onCancel} buttons="" />,
  );
  return screen.getByRole<HTMLDialogElement>("dialog");
}

function PageWithDialog() {
  const [isOpen, setIsOpen] = useState(false);
  const close = () => setIsOpen(false);
  return (
    <>
      <button onClick={() => setIsOpen(true)}>Forget…</button>
      {isOpen && <Dialog title="Forget Studio?" text="It leaves." onCancel={close} buttons="" />}
    </>
  );
}

it("gives the focus back to what had it before", async () => {
  const user = userEvent.setup();
  render(<PageWithDialog />);
  await user.click(screen.getByRole("button", { name: "Forget…" }));
  expect(screen.getByRole("heading", { name: "Forget Studio?" })).toHaveFocus();
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Forget…" })).toHaveFocus();
});

it("Escape cancels, and the browser does not close the dialog by itself", () => {
  const onCancel = vi.fn();
  const dialog = showDialog(onCancel);
  const wasLeftToTheBrowser = fireEvent.keyDown(screen.getByRole("heading"), { key: "Escape" });
  expect(wasLeftToTheBrowser).toBe(false);
  expect(onCancel).toHaveBeenCalledOnce();
  expect(dialog.open).toBe(true);
});

it("keeps the keyboard after a click beside its fields, so that Escape still works", async () => {
  const onCancel = vi.fn();
  const user = userEvent.setup();
  showDialog(onCancel);
  await user.click(screen.getByText("It leaves your devices."));
  await user.keyboard("{Escape}");
  expect(onCancel).toHaveBeenCalledOnce();
});

it("comes back when the browser closed it without an answer", () => {
  const dialog = showDialog();
  dialog.open = false;
  fireEvent(dialog, new Event("close"));
  expect(dialog.open).toBe(true);
  expect(screen.getByRole("heading", { name: "Forget Studio?" })).toHaveFocus();
});
