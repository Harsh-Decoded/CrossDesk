// Without a company font each phone uses its own.
const PHONE_FONTS = {
  android: "Roboto, system-ui, sans-serif",
  iphone: "-apple-system, BlinkMacSystemFont, Inter, system-ui, sans-serif",
};
const PHONE_RIGHTS = {
  sound: "Hear what this phone plays",
  control: "Tap and type here",
  clipboard: "Share the clipboard",
};
const PHONE_ACCESS = {
  ask: "Anyone I allow",
  password: "With a password too",
  only: "Only with a password",
  none: "Nobody",
};
const HOLD_KEYS = ["Ctrl", "Alt", "Shift", "Win"]; // stay down until the next key
const EXTRA_KEYS = [
  ...HOLD_KEYS,
  ...["Esc", "Tab", "↑", "↓", "←", "→", "Home", "End", "PgUp", "PgDn", "Del", "F1", "F2", "F5"],
];
// The line about files between this phone and a computer.
const fileLines = (name, company) => ({
  ready: {
    title: "3 files are ready",
    text: `Open a folder on ${name}, then tap Paste.`,
    next: "Paste",
  },
  sending: { title: "site-gate.jpg and 2 more", text: "Sending, 31 of 48 MB", moves: true },
  copied: { title: "3 files copied", text: `On ${name}, 48 MB`, next: "Save" },
  stopped: {
    title: "Not all files arrived",
    text: `Keep ${company} open until they are there.`,
    next: "Save",
    problem: true,
  },
});
const asOptions = (names) => names.map((name) => ({ id: name, label: name }));

class Component extends DCLogic {
  constructor(props) {
    super(props);
    this.state = {
      screen: props.screen ?? "home", // a page, "session", or the name of a note
      open: props.open ?? "front", // the device it is about
      line: props.line ?? "", // about files, see fileLines
      sheet: props.sheet ?? "", // "ask", "password", "forget", "people", "more" or none
      query: props.query ?? "",
      access: props.access ?? "ask",
      before: "", // the choice to go back to when the password question is cancelled
      passwordSet: needsPassword(props.access),
      copied: "",
      gone: [], // people whose session was ended
      rights: {}, // changes to what connected people can do
      forgotten: [],
      panel: props.panel ?? false, // the list of connected people is open
      touchReady: false, // Android lets others tap and type here
      refused: props.refused ?? false, // Android was asked to share the screen, and said no
      askAgain: false, // nobody is let in without asking any more
      hears: true, // the sound of the other device
      sound: props.sound ?? false, // Android has to allow it first
      soundRefused: props.soundRefused ?? false, // Android was asked to record audio, and said no
      clipboard: true,
      files: true,
      theme: "system",
      mode: "mouse",
      fitted: props.fitted ?? props.sideways ?? false,
      keys: props.keys ?? false,
      held: props.keys ? ["Ctrl"] : [],
      quality: "Balanced",
      theirPointer: true, // the mouse pointer of the other computer is shown
      monitor: SCREENS[0],
      mayTap: true,
      maySound: true,
      mayClipboard: true,
      always: false,
      password: "",
      repeat: "",
      problem: "",
    };
  }

  renderVals() {
    const { props, state } = this;
    const set = (change) => this.setState(change);
    const go = (screen, more) => () => set({ screen, sheet: "", copied: "", ...more });
    const flip = (name) => () => set({ [name]: !state[name] });

    const system = props.system ?? "android";
    const b = brandOf(props);
    const c = colorsOf(b, props.dark ?? false);
    const onPage = c.f.pale ? c.f : c; // for pictures on the page itself
    const corner = parseInt(b.corner, 10);
    const ownFont = (font) => (font === SYSTEM_FONT ? PHONE_FONTS[system] : font);
    const hosts = system === "android" && b.can !== "connect"; // an iPhone cannot be shared
    const finds = b.can !== "help";

    const everyone = [STUDIO, ...DEVICES];
    const devices = props.fresh // nothing saved yet
      ? knownDevices([DEVICES.find((d) => d.id === "room")], ["room"])
      : knownDevices(everyone, state.forgotten);
    const guests = hosts
      ? connectedRows(
          PHONE_GUESTS.slice(0, props.people ?? 0),
          everyone,
          state,
          set,
          c,
          PHONE_RIGHTS,
          true,
        )
      : [];
    const several = guests.length > 1;
    const visitor = guests.find((guest) => guest.id === state.open);
    const device = [...devices, ...DEVICES].find((d) => d.id === state.open) || DEVICES[0];
    const isPhone = device.os === "android";
    const sideways = props.sideways ?? false; // how the phone is held
    const isSession = state.screen === "session";
    const isNote = state.screen in NOTES;
    const mayControl = !(props.watch ?? false);
    const isOff = state.access === "none";
    const line = fileLines(device.name, b.company)[state.line];
    const note = noteAbout(state.screen, device, b.company, "phone");
    const copy = (what) => () => set({ copied: what });
    const copyText = (what) => (state.copied === what ? "Copied" : "Copy");

    // ---- the list of devices
    const words = state.query.trim().toLowerCase();
    const ids = ["studio", "front", "room", ...(hosts ? [] : ["pixel"]), "home", "till"];
    const found = ids
      .map((id) => devices.find((d) => d.id === id))
      .filter((d) => d && finds && !guests.some((guest) => guest.id === d.id))
      .filter((d) => !words || [d.name, d.code, d.addr].join(" ").toLowerCase().includes(words));
    const row = (d) => ({
      ...picture(d.os, d.near ? "lit" : "dark", c, 36),
      name: d.name,
      meta: SYSTEMS[d.os],
      when: d.when,
      open: go("computer", { open: d.id }),
    });

    return {
      yes: true,
      b,
      c,
      width: sideways ? "844px" : "390px",
      height: sideways ? "390px" : "844px",
      direction: isSession && sideways ? "row" : "column",
      sideways,
      font: ownFont(b.font),
      headFont: ownFont(b.headFont),
      round: Math.min(corner * 2, 24) + "px",
      sheetRound: Math.min(corner * 2.5, 28) + "px",
      hosts,
      finds,

      isHome: state.screen === "home",
      isComputer: state.screen === "computer",
      isVisitor: state.screen === "visitor" && !!visitor,
      isAccess: state.screen === "access",
      isActivity: state.screen === "activity",
      isSettings: state.screen === "settings",
      isSession: isSession && !sideways,
      isSideways: isSession && sideways,
      isNote,
      goHome: go("home", { query: "" }),
      goBack: go(state.screen === "activity" ? "settings" : "home"),
      goSettings: go("settings"),
      goAccess: go("access"),
      goActivity: go("activity"),
      call: go("waiting"),
      answer: go("session"),
      leave: go("ended"),

      query: state.query,
      typed: !!words,
      blank: !state.query,
      type: (event) => set({ query: event.target.value }),
      submit: (event) => event.preventDefault(),
      nothing: !!words && !found.length,
      fresh: props.fresh ?? false,
      groups: [
        { title: "On your network", rows: found.filter((d) => d.near).map(row) },
        { title: "Saved", rows: found.filter((d) => !d.near).map(row) },
      ].filter((group) => group.rows.length),
      self: picture("android", "lit", c, 34),
      copied: { own: copyText("own"), id: copyText("id"), address: copyText("address") },
      copyOwn: copy("own"),
      copyId: copy("id"),
      copyAddress: copy("address"),

      // Who is connected is in sight on every page: as a line at the bottom, during a session as
      // a small picture at the top. The page of a visitor already shows one of them.
      live: guests.length > (state.screen === "visitor" ? 1 : 0) && !isSession,
      watched: guests.length > 0,
      several,
      listed: !several || state.panel,
      opened: state.panel,
      toggle: flip("panel"),
      chevron: state.panel ? "rotate(180deg)" : "none",
      crowd: {
        ...picture("", "live", c, 36),
        n: String(guests.length),
        title: guests.length + " connected",
        meta: crowdText(guests),
        label: guests.length + " connected to this phone",
      },
      crowdInFrame: { ...picture("", "live", c.f, 28), n: String(guests.length) },
      showPeople: () => set({ sheet: "people" }),
      showingPeople: state.sheet === "people" && guests.length > 0,
      endAll: () =>
        set({
          gone: PHONE_GUESTS.map((guest) => guest.id),
          panel: false,
          sheet: "",
          screen: state.screen === "visitor" ? "home" : state.screen,
        }),
      guests: guests.map((guest) => ({
        ...guest,
        ...picture(guest.device.os, "live", c, 36),
        show: go("visitor", { open: guest.id }),
      })),
      visitor: visitor
        ? {
            ...visitor,
            ...picture(visitor.device.os, "live", onPage, 44),
            end: () => {
              visitor.end();
              set({ screen: "home", open: "front" });
            },
          }
        : {},

      now: {
        ...picture(
          device.os,
          (isNote ? !note.unseen : device.near) ? "lit" : "dark",
          onPage,
          isNote ? 64 : 44,
        ),
        name: device.name,
        code: device.code,
        addr: device.addr,
        last: device.last,
        about: `${SYSTEMS[device.os]}, ${device.near ? "on your network now" : "not on your network"}`,
      },
      note,
      saved: !!device.when,
      forgetting: state.sheet === "forget",
      askForget: () => set({ sheet: "forget" }),
      forget: go("home", { forgotten: [...state.forgotten, device.id] }),

      accessText: PHONE_ACCESS[state.access],
      choices: ACCESS.map((choice) => ({
        ...choice,
        on: state.access === choice.id,
        pick: () => {
          const { asks, ...change } = chooseAccess(state, choice.id);
          set({ ...change, refused: false, sheet: asks ? "password" : "" });
        },
      })),
      hasPassword: needsPassword(state.access),
      askPassword: () => set({ sheet: "password" }),
      settingPassword: state.sheet === "password",
      password: state.password,
      repeat: state.repeat,
      problem: state.problem,
      typePassword: (event) => set({ password: event.target.value, problem: "" }),
      typeRepeat: (event) => set({ repeat: event.target.value, problem: "" }),
      savePassword: () => {
        const problem = passwordProblem(state.password, state.repeat);
        set(problem ? { problem } : { ...PASSWORD_DONE, passwordSet: true, sheet: "" });
      },
      cancelPassword: () =>
        set({ ...PASSWORD_DONE, access: state.before || state.access, sheet: "" }),
      idStrength: isOff ? 0.45 : 1,
      refused: state.refused,
      onlyWatch: !state.touchReady && !isOff,
      allowTouch: () => set({ touchReady: true }),
      soundRefused: state.soundRefused && !state.sound,
      allowSound: () => set({ sound: true }),
      letIn: { ...picture("windows", "dark", c, 34), none: state.askAgain, some: !state.askAgain },
      makeItAsk: () => set({ askAgain: true }),

      days: this.log(),
      on: {
        sound: toggle(state.sound, flip("sound"), c, true),
        hears: toggle(state.hears, flip("hears"), c, true),
        clipboard: toggle(state.clipboard, flip("clipboard"), c, true),
        theirPointer: toggle(state.theirPointer, flip("theirPointer"), c, true),
        files: toggle(state.files, flip("files"), c, true),
      },
      theme: state.theme,
      themes: THEMES,
      pickTheme: (event) => set({ theme: event.target.value }),
      about:
        system === "iphone"
          ? "Version 1.3.2. On an iPhone you can connect to others, but not share this screen."
          : "Version 1.3.2",

      isPhone,
      isPc: !isPhone,
      mayHidePointer: !isPhone && mayControl,
      mayControl,
      canHear: !props.silent,
      silent: props.silent ?? false,
      controlsPhone: isPhone && mayControl,
      controlsPc: !isPhone && mayControl,
      pointer: mayControl && state.mode === "mouse",
      codeText: (mayControl ? "Code" : "Only watching, code") + " 418 902",
      mode: {
        mouse: state.mode === "mouse",
        touch: state.mode === "touch",
        name: state.mode === "mouse" ? "Mouse" : "Touch",
        pickMouse: () => set({ mode: "mouse" }),
        pickTouch: () => set({ mode: "touch" }),
        swap: () => set({ mode: state.mode === "mouse" ? "touch" : "mouse" }),
      },
      zoomed: !state.fitted,
      fitted: state.fitted,
      flipZoom: flip("fitted"),
      zoom: !state.fitted
        ? { x: "-44px", y: "-14px", width: "1280px", height: "720px", text: "17px" }
        : sideways
          ? { x: "calc(50% - 346px)", y: "0", width: "693px", height: "390px", text: "10px" }
          : { x: "0", y: "26%", width: "390px", height: "219px", text: "7px" },
      keysOpen: state.keys && !isPhone,
      keysBg: state.keys ? c.f.picked : "transparent",
      flipKeys: flip("keys"),
      extraKeys: EXTRA_KEYS.map((key) => {
        const held = state.held.includes(key);
        return {
          label: key,
          held,
          bg: held ? c.f.main : c.f.picked,
          ink: held ? c.f.onMain : c.f.ink,
          press: () => {
            if (!HOLD_KEYS.includes(key)) return set({ held: [] });
            set({ held: held ? state.held.filter((k) => k !== key) : [...state.held, key] });
          },
        };
      }),

      hasLine: !!line,
      line: {
        title: "",
        text: "",
        next: "",
        ...line,
        moves: !!line?.moves,
        waits: !line?.moves,
        side: line?.moves ? "16px" : "4px",
        ink: line?.problem ? c.danger : c.muted,
      },
      closeLine: () => set({ line: "" }),

      close: () => set({ sheet: "" }),
      moreOpen: state.sheet === "more",
      openMore: () => set({ sheet: "more" }),
      keyList: Object.entries(isPhone ? PHONE_KEYS : KEYS_ON_A_PHONE).map(([label, keys]) => ({
        label,
        keys,
      })),
      quality: state.quality,
      qualities: asOptions(QUALITIES),
      pickQuality: (event) => set({ quality: event.target.value }),
      monitor: state.monitor,
      monitors: asOptions(SCREENS),
      pickMonitor: (event) => set({ monitor: event.target.value }),

      asking: state.sheet === "ask",
      caller: picture("windows", "lit", c, 40),
      mayTap: state.mayTap,
      sharesSound: state.sound,
      maySound: state.maySound,
      mayClipboard: state.mayClipboard,
      always: state.always,
      flipTap: flip("mayTap"),
      flipSound: flip("maySound"),
      flipClipboard: flip("mayClipboard"),
      flipAlways: flip("always"),
    };
  }

  // The log of this phone, one group for each day.
  log() {
    const days = [];
    for (const entry of LOG.slice(0, 9)) {
      let day = days.find((d) => d.day === entry.day);
      if (!day) days.push((day = { day: entry.day, rows: [] }));
      const note = entry.note[0].toLowerCase() + entry.note.slice(1);
      day.rows.push({
        who: entry.device === "front" ? STUDIO.name : entry.who,
        what: entry.kind === "visit" ? entry.note : `${LOG_KINDS[entry.kind]}, ${note}`,
        at: entry.time,
        long: entry.long,
      });
    }
    return days;
  }
}
