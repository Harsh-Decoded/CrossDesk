import { useEffect, useState, type RefObject } from "react";

/**
 * Decides when the picture of the other screen has the keyboard, so that keys go there.
 *
 * `startsWithoutKeys`: someone was typing a password just now, and the rest of it must stay here.
 * Then the picture takes the keyboard only when it is clicked.
 */
export function useScreenFocus(
  canvasRef: RefObject<HTMLCanvasElement | null>,
  startsWithoutKeys: boolean,
) {
  const [waitsForClick, setWaitsForClick] = useState(startsWithoutKeys);

  // The picture has the keyboard whenever nothing here needs it: at the start, and when the tool,
  // the menu or the file that had it is gone. So this runs after every change.
  useEffect(() => {
    const isNowhere = document.activeElement === document.body;
    if (isNowhere && !waitsForClick) canvasRef.current?.focus();
  });

  // A click on a tool, on a file or beside them leaves the keyboard where it is.
  useEffect(() => {
    const keepFocus = (event: MouseEvent) => {
      if (event.target !== canvasRef.current) event.preventDefault();
    };
    document.addEventListener("mousedown", keepFocus);
    return () => document.removeEventListener("mousedown", keepFocus);
  }, [canvasRef]);

  return {
    waitsForClick,
    focusScreen: () => canvasRef.current?.focus(),
    onScreenFocused: () => setWaitsForClick(false),
  };
}
