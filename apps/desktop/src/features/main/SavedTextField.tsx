import { useState } from "react";

interface SavedTextFieldProps {
  label: string;
  value: string;
  width: number;
  /** Ends when the core has answered, also if it could not be saved. */
  onSave: (value: string) => Promise<void>;
}

/** A text that is saved when the person leaves the field or presses Enter. Escape undoes it. */
export function SavedTextField({ label, value, width, onSave }: SavedTextFieldProps) {
  const [draft, setDraft] = useState<string | null>(null);

  const save = async () => {
    if (draft !== null && draft !== value) await onSave(draft);
    // Now the field shows what the core has: the new text, or the old one if it was refused.
    setDraft(null);
  };

  return (
    <input
      type="text"
      className="text-field"
      aria-label={label}
      style={{ width }}
      autoComplete="off"
      value={draft ?? value}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={() => void save()}
      onKeyDown={(event) => {
        if (event.key === "Enter") event.currentTarget.blur();
        if (event.key === "Escape") setDraft(null);
      }}
    />
  );
}
