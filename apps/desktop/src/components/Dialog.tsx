import {
  useId,
  useLayoutEffect,
  useRef,
  type FormEvent,
  type KeyboardEvent,
  type ReactNode,
} from "react";

interface DialogProps {
  title: string;
  text: string;
  picture?: ReactNode;
  size?: "normal" | "small";
  /** Escape. It changes nothing. */
  onCancel: () => void;
  /** Enter in a field, and the button of type "submit". */
  onSubmit?: () => void;
  buttons: ReactNode;
  children?: ReactNode;
}

/**
 * A modal dialog of the browser: it keeps the focus inside and gives it back afterwards. The
 * first focus is on the title, so pressing Enter never says yes by accident.
 */
export function Dialog(props: DialogProps) {
  const { title, text, picture, size = "normal", onCancel, onSubmit, buttons, children } = props;
  const dialogRef = useRef<HTMLDialogElement>(null);
  const titleRef = useRef<HTMLHeadingElement>(null);
  const titleId = useId();

  const show = () => {
    const dialog = dialogRef.current;
    if (!dialog || dialog.open) return;
    dialog.showModal();
    titleRef.current?.focus();
  };

  // A normal effect cleans up after the dialog has left the page, too late to give back the focus.
  useLayoutEffect(() => {
    const dialog = dialogRef.current;
    show();
    return () => dialog?.close();
  }, []);

  // A browser that gets Escape several times closes the dialog without asking. So it never gets it.
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    onCancel();
  };

  const submit = (event: FormEvent) => {
    event.preventDefault();
    onSubmit?.();
  };

  return (
    <dialog
      ref={dialogRef}
      className={`dialog dialog--${size}`}
      aria-labelledby={titleId}
      // A click beside the fields leaves the keyboard here.
      tabIndex={-1}
      onKeyDown={onKeyDown}
      onCancel={(event) => {
        event.preventDefault();
        onCancel();
      }}
      onClose={show}
    >
      <form className="dialog__content" onSubmit={submit}>
        <div className="dialog__head">
          {picture}
          <div>
            <h2 id={titleId} ref={titleRef} tabIndex={-1} className="title">
              {title}
            </h2>
            <p className="muted">{text}</p>
          </div>
        </div>
        {children}
        <div className="dialog__buttons">{buttons}</div>
      </form>
    </dialog>
  );
}
