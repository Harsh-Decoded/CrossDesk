import type { Right, Words } from "../api/types";

interface NamedRight {
  right: Right;
  label: string;
}

/** The rights with their words, in the order of every screen. Hearing is not always possible. */
export function rightsList(words: Words, canHear: boolean): NamedRight[] {
  const hear: NamedRight = { right: "hear", label: words.mayHear };
  return [
    ...(canHear ? [hear] : []),
    { right: "control", label: words.mayControl },
    { right: "clipboard", label: words.mayClipboard },
    { right: "files", label: words.mayFiles },
  ];
}
