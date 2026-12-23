import type { ButtonHTMLAttributes, MouseEvent } from "react";

/** main: the one strong button. danger: removing something. The others are for the frame. */
type Kind = "main" | "plain" | "danger" | "frame" | "frame-main";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  kind?: Kind;
  /** The least width, so that buttons below each other line up. */
  width?: number;
  /** It is at work and does nothing. Unlike a disabled button it keeps the keyboard. */
  isBusy?: boolean;
}

/** Not even what a button of type "submit" does by itself. */
const doNothing = (event: MouseEvent) => event.preventDefault();

export function Button(props: ButtonProps) {
  const { kind = "plain", width, isBusy = false, type = "button", onClick, ...rest } = props;
  return (
    <button
      {...rest}
      type={type}
      aria-disabled={isBusy || undefined}
      onClick={isBusy ? doNothing : onClick}
      className={`button button--${kind} ${rest.className ?? ""}`}
      style={{ ...rest.style, minWidth: width }}
    />
  );
}
