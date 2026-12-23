import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { useAction } from "./useAction";

/** An action that goes on until the test ends it. */
function slowAction() {
  let finish: () => void = () => undefined;
  const action = vi.fn(() => new Promise<void>((resolve) => (finish = resolve)));
  return { action, finish: () => act(async () => finish()) };
}

describe("useAction", () => {
  it("does not start the same thing again while it is running", async () => {
    const { result } = renderHook(() => useAction());
    const { action, finish } = slowAction();
    void result.current.run(action);
    await expect(result.current.run(action)).resolves.toBe(false);
    expect(action).toHaveBeenCalledOnce();
    await finish();
    void result.current.run(action);
    expect(action).toHaveBeenCalledTimes(2);
  });

  it("starts something else meanwhile", () => {
    const { result } = renderHook(() => useAction());
    const { action } = slowAction();
    void result.current.run(action, "Front desk PC");
    void result.current.run(action, "Meeting room");
    expect(action).toHaveBeenCalledTimes(2);
  });

  it("can be tried again after it failed, and says what went wrong until then", async () => {
    const { result } = renderHook(() => useAction());
    const action = vi.fn().mockRejectedValueOnce("The file cannot be opened.");
    await act(async () => void (await result.current.run(action)));
    expect(result.current.problem).toBe("The file cannot be opened.");
    action.mockResolvedValueOnce(undefined);
    await act(async () => expect(await result.current.run(action)).toBe(true));
    expect(result.current.problem).toBeNull();
  });
});
