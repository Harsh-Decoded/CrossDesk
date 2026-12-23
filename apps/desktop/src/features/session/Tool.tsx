import { Icon, type IconName } from "../../components/Icon";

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
    <button type="button" className="tool" title={hint} aria-pressed={isOn} onClick={onClick}>
      <Icon name={icon} />
      {name}
    </button>
  );
}
