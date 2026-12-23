import type { ReactNode } from "react";

import type { Choice } from "../api/types";
import { Icon } from "./Icon";
import { Problem } from "./Rows";

interface SwitchProps {
  title: string;
  hint?: string;
  problem?: string | null;
  on: boolean;
  onChange: (on: boolean) => void;
}

/** A row with an on/off switch. The whole row can be clicked. */
export function Switch({ title, hint, problem, on, onChange }: SwitchProps) {
  return (
    <label className="row switch">
      <span className="row__label">
        <span className="switch__title">{title}</span>
        {hint && <span className="hint">{hint}</span>}
        <Problem text={problem} />
      </span>
      <span className="switch__control">
        <input
          type="checkbox"
          role="switch"
          aria-label={title}
          checked={on}
          onChange={(event) => onChange(event.target.checked)}
        />
        <span className="switch__track" aria-hidden="true" />
        <span className="switch__knob" aria-hidden="true" />
      </span>
    </label>
  );
}

interface CheckboxProps {
  checked: boolean;
  /** Without it the box is locked. */
  onChange?: (checked: boolean) => void;
  children: ReactNode;
}

export function Checkbox({ checked, onChange, children }: CheckboxProps) {
  return (
    <label className="checkbox">
      <input
        type="checkbox"
        checked={checked}
        disabled={!onChange}
        onChange={(event) => onChange?.(event.target.checked)}
      />
      <span>{children}</span>
    </label>
  );
}

interface SelectProps<Id extends string> {
  label: string;
  value: Id;
  options: Choice<Id>[];
  onChange: (id: Id) => void;
}

export function Select<Id extends string>({ label, value, options, onChange }: SelectProps<Id>) {
  const pick = (id: string) => {
    const option = options.find((entry) => entry.id === id);
    if (option) onChange(option.id);
  };
  return (
    <span className="select">
      <select aria-label={label} value={value} onChange={(event) => pick(event.target.value)}>
        {options.map((option) => (
          <option key={option.id} value={option.id}>
            {option.label}
          </option>
        ))}
      </select>
      <Icon name="down" size={14} className="select__arrow" />
    </span>
  );
}
