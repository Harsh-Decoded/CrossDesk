import { useEffect, useState } from "react";

import { Button } from "./Button";

const SHOW_COPIED_MS = 3000;

interface CopyButtonProps {
  text: string;
  /** What is copied, for a screen reader: "your ID". */
  what: string;
  kind?: "main" | "plain";
  width: number;
}

/** The answer appears where the action was: "Copy" turns into "Copied". */
export function CopyButton({ text, what, kind = "plain", width }: CopyButtonProps) {
  const [copied, setCopied] = useState("");
  const isCopied = copied !== "" && copied === text;

  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(""), SHOW_COPIED_MS);
    return () => clearTimeout(timer);
  }, [copied]);

  const copy = () =>
    void navigator.clipboard
      .writeText(text)
      .then(() => setCopied(text))
      .catch(() => undefined);

  return (
    <Button kind={kind} width={width} disabled={!text} onClick={copy}>
      <span aria-live="polite">{isCopied ? "Copied" : "Copy"}</span>
      <span className="visually-hidden"> {what}</span>
    </Button>
  );
}
