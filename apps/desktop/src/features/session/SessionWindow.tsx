import { useEffect } from "react";

import { currentWindow } from "../../api/appWindow";
import { WindowButtons } from "../../components/WindowButtons";
import { useTitleFocus } from "../../lib/useTitleFocus";
import { useStart } from "../../look";
import { LiveSession } from "./LiveSession";
import { NotePage } from "./NotePage";
import { OtherDevice } from "./OtherDevice";
import { useSession } from "./useSession";

/** The window of one session: connecting, the screen of the other device, and the end. */
export function SessionWindow() {
  const { look } = useStart();
  const session = useSession();
  useTitleFocus();
  const { target, view, passwordField, files, closeFile, showPictures, disconnect } = session;
  // A typed address turns into a device with a name once it has answered.
  const device = view?.kind === "live" ? view.session : target;
  const name = device?.name;

  useEffect(() => {
    if (name) void currentWindow().setTitle(`${name} - ${look.company}`);
  }, [name, look.company]);

  if (view?.kind === "live") {
    return (
      <LiveSession
        session={view.session}
        rights={view.rights}
        startsWithoutKeys={view.startsWithoutKeys}
        files={files}
        onCloseFile={closeFile}
        showPictures={showPictures}
        onDisconnect={disconnect}
      />
    );
  }
  return (
    <div className="window">
      <header className="title-bar" data-tauri-drag-region>
        <div className="title-bar__tools" data-tauri-drag-region>
          {target && <OtherDevice name={target.name} platform={target.platform} />}
        </div>
        <WindowButtons />
      </header>
      {view && (
        <NotePage
          target={target}
          note={view.note}
          passwordField={passwordField}
          onConnect={session.connect}
        />
      )}
    </div>
  );
}
