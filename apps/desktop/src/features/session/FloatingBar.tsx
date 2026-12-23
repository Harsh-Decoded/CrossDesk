import { useEffect, useRef, useState, type ReactNode } from "react";

const HIDE_AFTER_MS = 2500;
const TOP_EDGE_PX = 8;

interface FloatingBarProps {
  isPinned: boolean;
  children: ReactNode;
}

/**
 * The tools in full screen. They slide in when the pointer touches the top edge, and hide a moment
 * after it has left, unless they are pinned or one of them has the focus, as an open menu does.
 */
export function FloatingBar({ isPinned, children }: FloatingBarProps) {
  const [visible, setVisible] = useState(true);
  const [hovered, setHovered] = useState(false);
  const barRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const onMove = (event: PointerEvent) => {
      if (event.clientY <= TOP_EDGE_PX) setVisible(true);
    };
    window.addEventListener("pointermove", onMove);
    return () => window.removeEventListener("pointermove", onMove);
  }, []);

  useEffect(() => {
    if (!visible || isPinned || hovered) return;
    const hide = () => {
      if (!barRef.current?.contains(document.activeElement)) setVisible(false);
    };
    const timer = setInterval(hide, HIDE_AFTER_MS);
    return () => clearInterval(timer);
  }, [visible, isPinned, hovered]);

  const shown = visible || isPinned;
  return (
    <div
      ref={barRef}
      className={shown ? "floating-bar floating-bar--shown" : "floating-bar"}
      onPointerEnter={() => setHovered(true)}
      onPointerLeave={() => setHovered(false)}
      onFocus={() => setVisible(true)}
    >
      {children}
    </div>
  );
}
