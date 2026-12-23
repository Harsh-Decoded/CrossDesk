import type { ButtonHTMLAttributes } from "react";

/** main: the one strong button. danger: removing something. The others are for the frame. */
type Kind = "main" | "plain" | "danger" | "frame" | "frame-main";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  kind?: Kind;
  /** The least width, so that buttons below each other line up. */
  width?: number;
}

export function Button({ kind = "plain", width, type = "button", ...rest }: ButtonProps) {
  return (
    <button
      {...rest}
      type={type}
      className={`button button--${kind} ${rest.className ?? ""}`}
      style={{ ...rest.style, minWidth: width }}
    />
  );
}
