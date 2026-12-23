import type { KeyAction, Rights, StartedSession } from "../../api/types";
import { Button } from "../../components/Button";
import { Icon, type IconName } from "../../components/Icon";
import { useStart } from "../../look";
import { Menu, MenuChoice, MenuGroup, MenuKeys } from "./Menu";
import { Tool } from "./Tool";
import type { Tools } from "./useTools";

const BUTTON_ICONS: Record<string, IconName> = { back: "back", home: "home", recent: "recent" };

interface ToolbarProps {
  session: StartedSession;
  rights: Rights;
  /** Why nothing of the other device is heard. */
  noSound: string | null;
  tools: Tools;
}

/** Every tool with an icon and a word. */
export function Toolbar({ session, rights, noSound, tools }: ToolbarProps) {
  return (
    <div role="toolbar" aria-label="Session tools" className="toolbar">
      {rights.control ? (
        <KeyTools session={session} onPress={tools.pressKeys} />
      ) : (
        <p className="toolbar__watching">
          <Icon name="eye" />
          Only watching
        </p>
      )}
      <ViewMenu session={session} rights={rights} tools={tools} />
      {rights.hear && <SoundTool noSound={noSound} tools={tools} />}
      {rights.clipboard && (
        <Tool
          icon="clipboard"
          name="Clipboard"
          isOn={tools.sharesClipboard}
          onClick={tools.flipClipboard}
        />
      )}
      {rights.files && <Tool icon="file" name="Send a file" onClick={tools.sendFile} />}
      {tools.isFull ? (
        <>
          <Tool icon="small" name="Leave full screen" onClick={() => tools.showFull(false)} />
          <Tool
            icon="pin"
            name="Keep"
            hint="Keep the toolbar visible"
            isOn={tools.isPinned}
            onClick={tools.flipPin}
          />
        </>
      ) : (
        <Tool icon="full" name="Full screen" onClick={() => tools.showFull(true)} />
      )}
      <Button kind="frame-main" className="toolbar__end" onClick={tools.disconnect}>
        Disconnect
      </Button>
    </div>
  );
}

interface KeyToolsProps {
  session: StartedSession;
  onPress: (codes: number[]) => void;
}

/** The buttons of a phone, and keys that this computer would catch itself. */
function KeyTools({ session, onPress }: KeyToolsProps) {
  const [icon, name, width] = session.isPhone
    ? (["phone", "Phone", 220] as const)
    : (["keys", "Keys", 300] as const);
  const press = (action: KeyAction) => () => onPress(action.codes);
  return (
    <>
      {session.buttons.map((button) => (
        <Tool
          key={button.id}
          icon={BUTTON_ICONS[button.id] ?? "home"}
          name={button.label}
          onClick={press(button)}
        />
      ))}
      <Menu icon={icon} name={name} width={width}>
        {session.keys.map((key) => (
          <MenuKeys key={key.id} label={key.label} keys={key.keys} onPick={press(key)} />
        ))}
      </Menu>
    </>
  );
}

function ViewMenu({ session, rights, tools }: Omit<ToolbarProps, "noSound">) {
  const { words } = useStart();
  const hasScreens = !session.isPhone && session.screens.length > 1;
  // Who only watches needs the other pointer to follow what happens.
  const mayHidePointer = tools.showsPointer !== null && rights.control;
  return (
    <Menu icon="view" name="View" width={248}>
      <MenuGroup title="Size">
        <MenuChoice isOn={tools.size === "fit"} onPick={() => tools.setSize("fit")}>
          Fit to window
        </MenuChoice>
        <MenuChoice isOn={tools.size === "original"} onPick={() => tools.setSize("original")}>
          Original size
        </MenuChoice>
      </MenuGroup>
      <MenuGroup title="Quality">
        {words.qualities.map(({ id, label }) => (
          <MenuChoice key={id} isOn={tools.quality === id} onPick={() => tools.pickQuality(id)}>
            {label}
          </MenuChoice>
        ))}
      </MenuGroup>
      {hasScreens && (
        <MenuGroup title="Screen">
          {session.screens.map(({ id, label }) => (
            <MenuChoice key={id} isOn={tools.screenId === id} onPick={() => tools.pickScreen(id)}>
              {label}
            </MenuChoice>
          ))}
        </MenuGroup>
      )}
      {mayHidePointer && (
        <MenuGroup title="Other mouse pointer">
          <MenuChoice isOn={tools.showsPointer === true} onPick={() => tools.showPointer(true)}>
            Show
          </MenuChoice>
          <MenuChoice isOn={tools.showsPointer === false} onPick={() => tools.showPointer(false)}>
            Hide
          </MenuChoice>
        </MenuGroup>
      )}
    </Menu>
  );
}

/** Switches the sound on and off. "No sound" is no button, because nobody here can change it. */
function SoundTool({ noSound, tools }: Pick<ToolbarProps, "noSound" | "tools">) {
  if (noSound === null || !tools.hearsSound) {
    return <Tool icon="sound" name="Sound" isOn={tools.hearsSound} onClick={tools.flipSound} />;
  }
  return (
    <p role="status" className="toolbar__no-sound" title={noSound}>
      <Icon name="sound-off" />
      No sound
      <span className="visually-hidden">: {noSound}</span>
    </p>
  );
}
