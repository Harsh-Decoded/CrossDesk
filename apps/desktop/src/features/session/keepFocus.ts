import type { MouseEvent } from "react";

/** The remote screen keeps the focus when a tool is clicked, so typing goes on there. */
export const keepFocus = (event: MouseEvent) => event.preventDefault();
