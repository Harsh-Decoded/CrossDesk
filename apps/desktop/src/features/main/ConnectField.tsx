import type { FormEvent } from "react";

import { Button } from "../../components/Button";
import { Icon } from "../../components/Icon";

const CONNECT_TO = "Connect to name, ID or address";

interface ConnectFieldProps {
  text: string;
  onType: (text: string) => void;
  onConnect: () => void;
}

/** The one field to reach a device. Typing filters the list, Enter connects to what was typed. */
export function ConnectField({ text, onType, onConnect }: ConnectFieldProps) {
  const isTyped = text.trim() !== "";
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (isTyped) onConnect();
  };
  return (
    <form className="connect-field" onSubmit={submit}>
      <Icon name="search" size={17} stroke={1.6} />
      <input
        type="text"
        aria-label={CONNECT_TO}
        placeholder={CONNECT_TO}
        value={text}
        autoComplete="off"
        spellCheck={false}
        onChange={(event) => onType(event.target.value)}
      />
      {isTyped && (
        <Button type="submit" kind="main">
          Connect
        </Button>
      )}
    </form>
  );
}
