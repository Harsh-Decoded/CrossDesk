import { useEffect, useRef, type ReactNode } from "react";

interface DialogProps {
  open: boolean;
  labelledBy: string;
  onCancel: () => void;
  children: ReactNode;
}

/** Native modal dialog: traps focus, closes on Escape, restores focus afterwards. */
export function Dialog({ open, labelledBy, onCancel, children }: DialogProps) {
  const ref = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal?.();
    if (!open && dialog.open) dialog.close();
  }, [open]);

  return (
    <dialog
      ref={ref}
      className="dialog"
      aria-labelledby={labelledBy}
      onCancel={(event) => {
        event.preventDefault();
        onCancel();
      }}
    >
      {open && children}
    </dialog>
  );
}
