import { useEffect, useState, type ReactNode } from "react";

const HIDE_AFTER_MS = 2500;
const TOP_EDGE_PX = 8;

interface FloatingBarProps {
  pinned: boolean;
  children: ReactNode;
}

/**
 * Full-screen toolbar: slides in when the pointer touches the top edge,
 * hides again a moment after the pointer leaves, unless it is pinned.
 */
export function FloatingBar({ pinned, children }: FloatingBarProps) {
  const [visible, setVisible] = useState(true);
  const [hovered, setHovered] = useState(false);

  useEffect(() => {
    const onMove = (event: PointerEvent) => {
      if (event.clientY <= TOP_EDGE_PX) setVisible(true);
    };
    window.addEventListener("pointermove", onMove);
    return () => window.removeEventListener("pointermove", onMove);
  }, []);

  useEffect(() => {
    if (!visible || pinned || hovered) return;
    const timer = setTimeout(() => setVisible(false), HIDE_AFTER_MS);
    return () => clearTimeout(timer);
  }, [visible, pinned, hovered]);

  const shown = visible || pinned;
  return (
    <div
      className={shown ? "floating-bar floating-bar--shown" : "floating-bar"}
      onPointerEnter={() => setHovered(true)}
      onPointerLeave={() => setHovered(false)}
      onFocus={() => setVisible(true)}
    >
      {children}
    </div>
  );
}
