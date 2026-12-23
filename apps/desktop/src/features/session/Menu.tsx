import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from "react";

import { Icon, type IconName } from "../../components/Icon";

const CloseMenu = createContext<() => void>(() => undefined);

interface MenuProps {
  icon: IconName;
  name: string;
  width: number;
  children: ReactNode;
}

/** A tool that opens a list. Escape, a choice or a click elsewhere closes it. */
export function Menu({ icon, name, width, children }: MenuProps) {
  const [isOpen, setIsOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  /** Where the focus was before: usually on the remote screen. */
  const focusBefore = useRef<HTMLElement | null>(null);
  const listId = useId();

  const open = () => {
    const { activeElement } = document;
    const isSomewhere = activeElement instanceof HTMLElement && activeElement !== document.body;
    focusBefore.current = isSomewhere ? activeElement : buttonRef.current;
    setIsOpen(true);
  };
  const close = useCallback(() => {
    setIsOpen(false);
    focusBefore.current?.focus();
  }, []);

  useEffect(() => {
    if (!isOpen) return;
    entries(listRef.current)[0]?.focus();
    const onPointer = (event: PointerEvent) => {
      if (event.target instanceof Node && !rootRef.current?.contains(event.target)) close();
    };
    // Before anything else hears the click, so what was clicked can still take the focus.
    document.addEventListener("pointerdown", onPointer, { capture: true });
    return () => document.removeEventListener("pointerdown", onPointer, { capture: true });
  }, [isOpen, close]);

  // The entry with the focus can disappear, for example when a right is taken away. This runs
  // before the picture takes the keyboard (useScreenFocus).
  useLayoutEffect(() => {
    if (isOpen && document.activeElement === document.body) entries(listRef.current)[0]?.focus();
  });

  const onKey = (event: KeyboardEvent) => {
    if (event.key === "Escape" || event.key === "Tab") {
      event.preventDefault();
      close();
      return;
    }
    const all = entries(listRef.current);
    const now = all.findIndex((entry) => entry === document.activeElement);
    const next: Record<string, number> = {
      ArrowDown: (now + 1) % all.length,
      ArrowUp: (now - 1 + all.length) % all.length,
      Home: 0,
      End: all.length - 1,
    };
    const index = next[event.key];
    if (index === undefined) return;
    event.preventDefault();
    all[index]?.focus();
  };

  return (
    <div className="menu" ref={rootRef}>
      <button
        ref={buttonRef}
        type="button"
        className="tool"
        aria-haspopup="menu"
        aria-expanded={isOpen}
        aria-controls={isOpen ? listId : undefined}
        onClick={isOpen ? close : open}
      >
        <Icon name={icon} />
        {name}
        <Icon name="down" size={12} stroke={2} />
      </button>
      {isOpen && (
        <div
          ref={listRef}
          id={listId}
          role="menu"
          tabIndex={-1}
          aria-label={name}
          className="menu__list"
          style={{ width }}
          onKeyDown={onKey}
        >
          <CloseMenu.Provider value={close}>{children}</CloseMenu.Provider>
        </div>
      )}
    </div>
  );
}

function entries(list: HTMLElement | null): HTMLElement[] {
  return Array.from(list?.querySelectorAll<HTMLElement>("button") ?? []);
}

/** Choices that belong together. Their title is read out with them. */
export function MenuGroup(props: { title: string; children: ReactNode }) {
  const titleId = useId();
  return (
    <div role="group" aria-labelledby={titleId}>
      <p id={titleId} className="menu__title">
        {props.title}
      </p>
      {props.children}
    </div>
  );
}

/** One of several choices. The chosen one has a tick. */
export function MenuChoice(props: { isOn: boolean; onPick: () => void; children: ReactNode }) {
  const close = useContext(CloseMenu);
  const pick = () => {
    props.onPick();
    close();
  };
  return (
    <button
      type="button"
      role="menuitemradio"
      aria-checked={props.isOn}
      className="menu__entry"
      onClick={pick}
    >
      <Icon name="tick" size={16} stroke={2} className="menu__tick" />
      {props.children}
    </button>
  );
}

/** Keys that are pressed on the other device. */
export function MenuKeys(props: { label: string; keys: string; onPick: () => void }) {
  const close = useContext(CloseMenu);
  const pick = () => {
    props.onPick();
    close();
  };
  return (
    <button type="button" role="menuitem" className="menu__entry menu__entry--keys" onClick={pick}>
      <span>{props.label}</span>
      <span className="muted">{props.keys}</span>
    </button>
  );
}
