import type { Right, Words } from "../api/types";

/** The three rights with their words, in the order of every screen. */
export function rightsList(words: Words): { right: Right; label: string }[] {
  return [
    { right: "control", label: words.mayControl },
    { right: "clipboard", label: words.mayClipboard },
    { right: "files", label: words.mayFiles },
  ];
}
