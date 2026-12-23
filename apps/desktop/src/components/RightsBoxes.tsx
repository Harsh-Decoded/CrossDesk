import { useId, type ReactNode } from "react";

import type { Rights } from "../api/types";
import { useStart } from "../look";
import { rightsList } from "../lib/rights";
import { Checkbox } from "./Fields";

interface RightsBoxesProps {
  legend: string;
  rights: Rights;
  onChange: (rights: Rights) => void;
  /** More boxes below. */
  children?: ReactNode;
}

/** What someone may do. Seeing the screen is always part of it, so that box is locked. */
export function RightsBoxes({ legend, rights, onChange, children }: RightsBoxesProps) {
  const { words } = useStart();
  const legendId = useId();
  return (
    <div role="group" aria-labelledby={legendId}>
      <p id={legendId} className="rights-legend">
        {legend}
      </p>
      <Checkbox checked>See this screen</Checkbox>
      {rightsList(words).map(({ right, label }) => (
        <Checkbox
          key={right}
          checked={rights[right]}
          onChange={(on) => onChange({ ...rights, [right]: on })}
        >
          {label}
        </Checkbox>
      ))}
      {children}
    </div>
  );
}
