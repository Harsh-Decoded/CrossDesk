const VIEWS = {
  Size: ["Fit to window", "Original size"],
  Quality: QUALITIES,
  Screen: SCREENS,
  [THEIR_POINTER]: ["Show", "Hide"],
};

class Component extends DCLogic {
  constructor(props) {
    super(props);
    this.state = {
      state: props.state ?? "live", // "live", or the name of a note
      menu: props.menu ?? "", // "keys", "view" or none
      full: props.full ?? false,
      pinned: false,
      sound: true,
      clipboard: true,
      sending: props.sending ?? false,
      Size: "Fit to window",
      Quality: "Balanced",
      Screen: SCREENS[0],
      [THEIR_POINTER]: props.pointer ?? "Show",
    };
  }

  renderVals() {
    const { props, state } = this;
    const set = (change) => this.setState(change);
    const b = brandOf(props);
    const c = colorsOf(b, props.dark ?? false);

    const isPhone = props.host === "phone";
    const host = DEVICES.find((device) => device.id === (isPhone ? "pixel" : "front"));
    const onlyWatches = props.watch ?? false;
    const isLive = state.state === "live";
    const note = noteAbout(state.state, host, b.company, "computer");
    const lit = (on) => (on ? c.f.picked : "transparent");
    const openMenu = (menu) => () => set({ menu: state.menu === menu ? "" : menu });
    const list = (keys) => Object.entries(keys).map(([label, combo]) => ({ label, keys: combo }));

    return {
      b,
      c,
      host,
      isLive,
      isNote: !isLive,
      framed: !(isLive && state.full),
      full: isLive && state.full,
      windowed: !state.full,
      titleBar: windowButtons(state, set, c.f),
      isComputer: !isPhone,
      isPhone,
      there: picture(host.os, "lit", c.f, 22),
      big: picture(host.os, note.unseen ? "dark" : "lit", c, 64),
      pointer: state[THEIR_POINTER] === "Show",
      fitWidth: state.full ? "calc(100vh * 16 / 9)" : "calc((100vh - 44px) * 16 / 9)",

      viewOnly: onlyWatches,
      mayControl: !onlyWatches,
      canHear: !props.silent,
      silent: props.silent ?? false,
      mayShare: !onlyWatches,
      keys: state.menu === "keys",
      keysBg: lit(state.menu === "keys"),
      openKeys: openMenu("keys"),
      view: state.menu === "view",
      viewBg: lit(state.menu === "view"),
      openView: openMenu("view"),
      closeMenu: () => set({ menu: "" }),
      computerKeys: list(COMPUTER_KEYS),
      phoneKeys: list(PHONE_KEYS),
      views: Object.entries(VIEWS)
        .filter(([title]) => !(isPhone && title === "Screen"))
        .filter(([title]) => title !== THEIR_POINTER || !(isPhone || onlyWatches))
        .map(([title, labels]) => ({
          title,
          items: labels.map((label) => ({
            label,
            on: state[title] === label,
            bg: state[title] === label ? c.group : "transparent",
            mark: state[title] === label ? 1 : 0,
            pick: () => set({ [title]: label }),
          })),
        })),

      sound: state.sound,
      soundBg: lit(state.sound),
      flipSound: () => set({ sound: !state.sound }),
      clipboard: state.clipboard,
      clipboardBg: lit(state.clipboard),
      flipClipboard: () => set({ clipboard: !state.clipboard }),
      goFull: () => set({ full: true, menu: "" }),
      leaveFull: () => set({ full: false, menu: "" }),
      pinned: state.pinned,
      pinBg: lit(state.pinned),
      flipPin: () => set({ pinned: !state.pinned }),
      sending: state.sending,
      stopSending: () => set({ sending: false }),

      note,
      again: () => set({ state: "waiting" }),
      end: () => set({ state: "ended", menu: "", full: false }),
      enter: (event) => {
        event.preventDefault();
        set({ state: "live", menu: "" });
      },
    };
  }
}
