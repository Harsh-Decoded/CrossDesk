import type { LucideIcon } from "lucide-react";

interface IconButtonProps {
  icon: LucideIcon;
  label: string;
  onClick: () => void;
  pressed?: boolean;
  danger?: boolean;
}

/** A square button with an icon. The label is its tooltip and its accessible name. */
export function IconButton({ icon: Icon, label, onClick, pressed, danger }: IconButtonProps) {
  return (
    <button
      type="button"
      className={danger ? "icon-button icon-button--danger" : "icon-button"}
      aria-label={label}
      title={label}
      aria-pressed={pressed}
      onClick={onClick}
    >
      <Icon size={18} aria-hidden="true" />
    </button>
  );
}
