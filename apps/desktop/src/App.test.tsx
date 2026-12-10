import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { App } from "./App";
import { BackendContext } from "./api";
import { createMockBackend } from "./api/mockBackend";
import type { ConnectRequest } from "./api/types";

// jsdom has no <dialog> modal support.
HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close = function close(this: HTMLDialogElement) {
  this.removeAttribute("open");
};

function renderApp(options: Parameters<typeof createMockBackend>[0] = {}) {
  const mock = createMockBackend(options);
  render(
    <BackendContext.Provider value={mock.backend}>
      <App />
    </BackendContext.Provider>,
  );
  return mock;
}

describe("App", () => {
  it("shows this computer's ID and recent devices, and nearby ones under Devices", async () => {
    const user = userEvent.setup();
    renderApp();
    expect(await screen.findByLabelText("Device ID K7QM 2XAD 4FTR")).toBeInTheDocument();
    expect(await screen.findByText("Home office")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Devices" }));
    expect(await screen.findByText("Front desk PC")).toBeInTheDocument();
  });

  it("asks for consent and shows the live banner after allowing", async () => {
    const user = userEvent.setup();
    const mock = renderApp();
    await screen.findByText("Allow remote control");
    act(() => mock.simulate.incomingRequest());

    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByText("418 902")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Allow" }));

    const banner = await screen.findByRole("region", { name: "Active remote session" });
    expect(banner).toHaveTextContent("Ana's laptop is controlling this computer");

    await user.click(within(banner).getByRole("button", { name: "Manage" }));
    const manage = await screen.findByRole("dialog", { name: "Connected devices" });
    const clipboard = within(manage).getByRole("switch", { name: "Share the clipboard" });
    expect(clipboard).toBeChecked();
    await user.click(clipboard);
    await waitFor(() => expect(clipboard).not.toBeChecked());
    await user.click(within(manage).getByRole("button", { name: "Close" }));

    await user.click(within(banner).getByRole("button", { name: "End session" }));
    await waitFor(() =>
      expect(screen.queryByRole("region", { name: "Active remote session" })).toBeNull(),
    );
  });

  it("closes a request when the other device stops waiting", async () => {
    const mock = renderApp();
    await screen.findByText("Allow remote control");
    let requestId = "";
    act(() => {
      requestId = mock.simulate.incomingRequest();
    });
    expect(await screen.findByRole("dialog")).toHaveTextContent("Ana's laptop wants to connect");

    act(() => mock.simulate.requestWithdrawn(requestId));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("keeps the next request when a closed one is answered late", async () => {
    const user = userEvent.setup();
    const mock = renderApp();
    await screen.findByText("Allow remote control");
    let finishAnswer: () => void = () => undefined;
    mock.backend.answerConsent = () =>
      new Promise<void>((resolve) => {
        finishAnswer = resolve;
      });
    let first = "";
    act(() => {
      first = mock.simulate.incomingRequest();
    });
    await user.click(
      within(await screen.findByRole("dialog")).getByRole("button", { name: "Allow" }),
    );

    // The first viewer gives up while the answer is on its way, and a second one asks.
    act(() => mock.simulate.requestWithdrawn(first));
    act(() => void mock.simulate.incomingRequest());
    await act(async () => finishAnswer());

    expect(await screen.findByRole("dialog")).toHaveTextContent("wants to connect");
  });

  it("opens a session window for a device ID", async () => {
    const user = userEvent.setup();
    const opened: ConnectRequest[] = [];
    renderApp({ onOpenSession: (request) => opened.push(request) });
    await user.type(await screen.findByLabelText("Device ID or address"), "M2PL-8QHT-ZX4C");
    await user.click(screen.getByRole("button", { name: "Connect" }));
    expect(opened).toEqual([{ address: "M2PL-8QHT-ZX4C", method: "attended", remember: true }]);
  });

  it("saves a settings switch at once", async () => {
    const user = userEvent.setup();
    const mock = renderApp();
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    await user.click(await screen.findByRole("switch", { name: /Start CrossDesk when I sign in/ }));
    expect((await mock.backend.getSettings()).launchAtStartup).toBe(true);
    await user.click(
      await screen.findByRole("switch", { name: /Let people connect before anyone signs in/ }),
    );
    expect((await mock.backend.getSettings()).signInAccess).toBe(true);
  });

  it("removes a trusted device", async () => {
    const user = userEvent.setup();
    vi.spyOn(window, "confirm").mockReturnValue(true);
    renderApp();
    await user.click(await screen.findByRole("button", { name: "Devices" }));
    await user.click(await screen.findByRole("button", { name: "Remove access" }));
    expect(
      await screen.findByText(
        "No trusted devices. Every connection needs your approval or the password.",
      ),
    ).toBeInTheDocument();
  });
});
