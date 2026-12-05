import { act, render, screen } from "@testing-library/react";

import { BackendContext } from "../../api";
import { createMockBackend } from "../../api/mockBackend";
import type { ConnectRequest } from "../../api/types";
import { SessionWindow } from "./SessionWindow";

function renderWindow(pending: ConnectRequest) {
  const mock = createMockBackend({ pending });
  render(
    <BackendContext.Provider value={mock.backend}>
      <SessionWindow />
    </BackendContext.Provider>,
  );
  return mock;
}

describe("SessionWindow", () => {
  it("reports a wrong password", async () => {
    renderWindow({
      address: "192.168.1.31",
      method: "password",
      password: "nope",
      remember: false,
    });
    expect(
      await screen.findByText("Wrong password or the device is not trusted."),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Close window" })).toBeInTheDocument();
  });

  it("shows the toolbar, then the end of the session", async () => {
    const mock = renderWindow({
      address: "192.168.1.31",
      method: "trustedDevice",
      remember: false,
    });
    const toolbar = await screen.findByRole("toolbar", { name: "Session tools" });
    expect(toolbar).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Disconnect" })).toBeInTheDocument();

    act(() => mock.simulate.remoteEnded());
    expect(await screen.findByText("Session ended")).toBeInTheDocument();
    expect(screen.getByText("The other computer ended the session.")).toBeInTheDocument();
  });
});
