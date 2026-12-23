import { Icon, type IconName } from "../../components/Icon";
import { keepFocus } from "./keepFocus";

interface ToolProps {
  icon: IconName;
  name: string;
  hint?: string;
  /** For a tool that is on or off. */
  isOn?: boolean;
  onClick: () => void;
}

export function Tool({ icon, name, hint, isOn, onClick }: ToolProps) {
  return (
    <button
      type="button"
      className="tool"
      title={hint}
      aria-pressed={isOn}
      onMouseDown={keepFocus}
      onClick={onClick}
    >
      <Icon name={icon} />
      {name}
    </button>
  );
}
