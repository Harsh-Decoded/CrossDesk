import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { App } from "./App";
import { BackendContext } from "./api";
import { createMockBackend } from "./api/mockBackend";

// jsdom has no <dialog> modal support.
HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close = function close(this: HTMLDialogElement) {
  this.removeAttribute("open");
};

function renderApp() {
  const mock = createMockBackend();
  render(
    <BackendContext.Provider value={mock.backend}>
      <App />
    </BackendContext.Provider>,
  );
  return mock;
}

describe("App", () => {
  it("shows this computer's ID and nearby devices", async () => {
    renderApp();
    expect(await screen.findByLabelText("Device ID K7QM 2XAD 4FTR")).toBeInTheDocument();
    expect(await screen.findByText("Front desk PC")).toBeInTheDocument();
  });

  it("asks for consent and shows the live banner after allowing", async () => {
    const user = userEvent.setup();
    const mock = renderApp();
    await screen.findByText("This computer");
    act(() => mock.simulate.incomingRequest());

    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByText("418 902")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Allow" }));

    const banner = await screen.findByRole("region", { name: "Active remote session" });
    expect(banner).toHaveTextContent("Ana's laptop is controlling this computer");

    await user.click(within(banner).getByRole("button", { name: "End session" }));
    await waitFor(() =>
      expect(screen.queryByRole("region", { name: "Active remote session" })).toBeNull(),
    );
  });

  it("reports a wrong password", async () => {
    const user = userEvent.setup();
    renderApp();
    await user.type(await screen.findByLabelText("Address"), "192.168.1.31");
    await user.click(screen.getByRole("radio", { name: "Password" }));
    await user.type(screen.getByLabelText("Password of the other device"), "nope-nope");
    await user.click(screen.getByRole("button", { name: "Connect" }));
    expect(
      await screen.findByText("Wrong password or the device is not trusted."),
    ).toBeInTheDocument();
  });

  it("removes a trusted device", async () => {
    const user = userEvent.setup();
    vi.spyOn(window, "confirm").mockReturnValue(true);
    renderApp();
    await user.click(await screen.findByRole("button", { name: "Trusted devices" }));
    await user.click(await screen.findByRole("button", { name: "Remove access" }));
    expect(
      await screen.findByText(
        "No trusted devices. Every connection needs your approval or the password.",
      ),
    ).toBeInTheDocument();
  });
});
