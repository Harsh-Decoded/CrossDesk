import type { ConnectRequest } from "../api/types";

/**
 * With a password: sign in with it. Without one: ask the person at the other device,
 * who is skipped automatically when this device is on their trusted list.
 */
export function connectRequest(address: string, password = ""): ConnectRequest {
  const target = address.trim();
  if (password) return { address: target, method: "password", password, remember: true };
  return { address: target, method: "attended", remember: true };
}
