import { useEffect, useState } from "react";

import { Button } from "./Button";
import { Problem } from "./Rows";

const SHOW_COPIED_MS = 3000;
const NOT_COPIED = "This could not be copied. Try again.";

interface CopyButtonProps {
  text: string;
  /** What is copied, for a screen reader: "your ID". */
  what: string;
  kind?: "main" | "plain";
  width: number;
}

/** The answer appears where the action was: "Copy" turns into "Copied", or a line says why not. */
export function CopyButton({ text, what, kind = "plain", width }: CopyButtonProps) {
  const [copied, setCopied] = useState("");
  const [hasFailed, setHasFailed] = useState(false);
  const isCopied = copied !== "" && copied === text;

  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(""), SHOW_COPIED_MS);
    return () => clearTimeout(timer);
  }, [copied]);

  const copy = async () => {
    setHasFailed(false);
    try {
      await navigator.clipboard.writeText(text);
      setCopied(text);
    } catch {
      setCopied("");
      setHasFailed(true);
    }
  };

  return (
    <>
      <Problem text={hasFailed ? NOT_COPIED : null} />
      <Button kind={kind} width={width} disabled={!text} onClick={() => void copy()}>
        <span aria-live="polite">{isCopied ? "Copied" : "Copy"}</span>
        <span className="visually-hidden"> {what}</span>
      </Button>
    </>
  );
}
