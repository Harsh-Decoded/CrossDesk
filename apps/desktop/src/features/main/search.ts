/** What the device list looks for. */
export interface Search {
  typed: string;
  /** The IDs of several devices with the typed name: the person has to choose one. */
  sameName: string[];
}

export const NO_SEARCH: Search = { typed: "", sameName: [] };
