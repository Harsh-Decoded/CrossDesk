import type { Device, Look, Overview, Person } from "../../api/types";

/** What the page beside the list shows. */
export type Place =
  | { page: "self" | "trusted" | "activity" | "settings" }
  /** Another device. While it is connected, the page is about the person at it. */
  | { page: "device"; id: string; sessionId?: string };

export type Shown =
  | { page: "self" | "trusted" | "activity" | "settings" }
  | { page: "device"; device: Device }
  | { page: "person"; person: Person };

/** The same text for as long as the same page is shown. */
export function pageKey(shown: Shown): string {
  switch (shown.page) {
    case "device":
      return `device ${shown.device.id}`;
    case "person":
      return `person ${shown.person.sessionId}`;
    default:
      return shown.page;
  }
}

/** Devices that are not connected now, each one once. */
export function listedDevices({ devices, people }: Overview): Device[] {
  const isConnected = (id: string) => people.persons.some((person) => person.deviceId === id);
  return [...devices.near, ...devices.saved].filter((device) => !isConnected(device.id));
}

/** The page for a place. A device that is gone gives way to this computer. */
export function shownPage(place: Place, overview: Overview, look: Look): Shown {
  const { persons } = overview.people;
  if (place.page === "device") {
    const person =
      persons.find((entry) => entry.sessionId === place.sessionId) ??
      persons.find((entry) => entry.deviceId === place.id);
    if (person) return { page: "person", person };
    const device = listedDevices(overview).find((entry) => entry.id === place.id);
    if (device) return { page: "device", device };
  } else if (place.page === "settings" || look.canBeSeen) {
    return place;
  }
  if (look.canBeSeen) return { page: "self" };
  // An app that only connects to others has no page for this computer.
  const [first] = listedDevices(overview);
  return first ? { page: "device", device: first } : { page: "settings" };
}
