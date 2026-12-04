import type { Permissions } from "../api/types";
import { PERMISSION_LABELS } from "../lib/labels";

interface PermissionChecksProps {
  legend: string;
  value: Permissions;
  onChange: (value: Permissions) => void;
}

/** Seeing the screen is always part of a session, so that box cannot be cleared. */
export function PermissionChecks({ legend, value, onChange }: PermissionChecksProps) {
  return (
    <fieldset className="checks">
      <legend>{legend}</legend>
      {PERMISSION_LABELS.map(({ key, label }) => (
        <label key={key}>
          <input
            type="checkbox"
            checked={value[key]}
            disabled={key === "viewScreen"}
            onChange={(event) => onChange({ ...value, [key]: event.target.checked })}
          />
          {label}
        </label>
      ))}
    </fieldset>
  );
}
