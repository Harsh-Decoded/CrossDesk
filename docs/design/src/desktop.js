const PAGES = ["self", "trusted", "activity", "settings"];
const RIGHTS = {
  sound: "Hear what this computer plays",
  control: "Use the mouse and keyboard",
  clipboard: "Share the clipboard",
};
const OFFERS = {
  maySound: "Hear what this computer plays",
  mayControl: "Use the mouse and keyboard",
  mayClipboard: "Share the clipboard",
  mayFiles: "Send and receive files",
};
const TRANSFERS = [
  {
    name: "site-photos.zip",
    note: "Coming in, 31 of 48 MB",
    done: "65%",
    busy: true,
    act: "Cancel",
  },
  { name: "price-list.xlsx", note: "84 KB, saved in Downloads", busy: false, act: "Show" },
];

class Component extends DCLogic {
  constructor(props) {
    super(props);
    const onlyConnects = brandOf(props).can === "connect";
    this.state = {
      open: props.open ?? (onlyConnects ? "front" : "self"), // a page, or the id of a device
      query: props.query ?? "",
      dialog: props.dialog ?? "", // "ask", "password", "forget" or none
      access: props.access ?? "ask",
      before: "", // the choice to go back to when the password question is cancelled
      passwordSet: needsPassword(props.access),
      copied: "",
      gone: [], // people whose session was ended
      rights: {}, // changes to what connected people can do
      forgotten: [],
      askAgain: [], // devices that are no longer let in without asking
      day: null, // the bar of the chart under the pointer
      filter: "all",
      theme: "system",
      start: true,
      sound: true,
      clipboard: true,
      files: true,
      maySound: true,
      mayControl: true,
      mayClipboard: true,
      mayFiles: false,
      remember: false,
      early: false,
      password: "",
      repeat: "",
      problem: "",
    };
  }

  renderVals() {
    const { props, state } = this;
    const set = (change) => this.setState(change);
    const go = (open) => () => set({ open, query: "", copied: "" });
    const flip = (name) => () => set({ [name]: !state[name] });

    const b = brandOf(props);
    const c = colorsOf(b, props.dark ?? false);
    const fresh = props.fresh ?? false; // nothing saved yet
    const here = { ...HERE, os: props.system ?? HERE.os };
    const canConnect = b.can !== "help";
    const canHost = b.can !== "connect";

    // ---- the list on the left
    const guests = connectedRows(
      GUESTS.slice(0, props.people ?? 0),
      DEVICES,
      state,
      set,
      c,
      RIGHTS,
    );
    const guest = guests.find((g) => g.id === state.open);
    const words = state.query.trim().toLowerCase();
    const matches = (d) =>
      !words || [d.name, d.code, d.addr].some((text) => text.toLowerCase().includes(words));
    const devices = fresh
      ? knownDevices([DEVICES.find((d) => d.id === "room")], ["room"])
      : knownDevices(DEVICES, state.forgotten);
    const found = devices.filter(
      (d) => canConnect && matches(d) && !guests.some((g) => g.id === d.id),
    );
    const selected = ["trusted", "activity"].includes(state.open) ? "self" : state.open;
    const highlight = (id) => ({
      current: selected === id,
      bg: selected === id ? c.f.picked : "transparent",
      open: go(id),
    });
    const row = (d) => ({
      ...picture(d.os, d.near ? "lit" : "dark", c.f, 28),
      ...highlight(d.id),
      name: d.name,
      meta: d.id === "self" ? "This computer" : SYSTEMS[d.os],
      when: d.when || "",
    });
    const groups = [
      { title: "", rows: words || !canHost ? [] : [row(here)] },
      { title: "On your network", rows: found.filter((d) => d.near).map(row) },
      { title: "Saved", rows: found.filter((d) => !d.near).map(row) },
    ].filter((group) => group.rows.length);

    // ---- the page on the right
    const page = PAGES.includes(state.open) ? state.open : guest ? "guest" : "device";
    const letIn = devices.filter((d) => d.may && !state.askAgain.includes(d.id));
    const device = devices.find((d) => d.id === state.open);
    const visits = LOG.filter(
      (entry) => canHost && !fresh && entry.kind === "visit" && entry.device === state.open,
    );
    const copy = (what) => () => set({ copied: what });
    const copyText = (what) => (state.copied === what ? "Copied" : "Copy");

    return {
      yes: true,
      b,
      c,
      height: props.frameHeight ? props.frameHeight + "px" : "100vh",
      titleBar: windowButtons(state, set, c.f),

      canConnect,
      canHost,
      query: state.query,
      typed: !!words,
      blank: !state.query,
      type: (event) => set({ query: event.target.value }),
      submit: (event) => event.preventDefault(),
      groups,
      nothing: !!words && !found.length,
      fresh,
      live: guests.length > 0,
      several: guests.length > 1,
      guests: guests.map((g) => ({
        ...g,
        ...picture(g.device.os, "live", c.f, 28),
        ...highlight(g.id),
      })),
      guest: guest || {},
      endAll: () => set({ gone: GUESTS.map((g) => g.id), open: "self" }),

      isSelf: page === "self",
      isDevice: page === "device",
      isGuest: page === "guest",
      isTrusted: page === "trusted",
      isActivity: page === "activity",
      isSettings: page === "settings",
      settingsBg: page === "settings" ? c.f.picked : "transparent",
      goSelf: go("self"),
      goTrusted: go("trusted"),
      goActivity: go("activity"),
      goSettings: go("settings"),

      here: { ...picture(here.os, "lit", c, 40), about: "This computer, " + SYSTEMS[here.os] },
      warned: props.warned ?? false,
      used: !fresh,
      idStrength: state.access === "none" || props.warned ? 0.45 : 1,
      copied: { id: copyText("id"), address: copyText("address") },
      copyId: copy("id"),
      copyAddress: copy("address"),

      access: state.access,
      choices: ACCESS,
      rule: ACCESS.find((choice) => choice.id === state.access),
      hasPassword: needsPassword(state.access),
      pickAccess: (event) => {
        const { asks, ...choice } = chooseAccess(state, event.target.value);
        set({ ...choice, dialog: asks ? "password" : "" });
      },
      askPassword: () => set({ dialog: "password" }),

      trustedText:
        letIn.length > 2
          ? letIn.length + " devices"
          : letIn.map((d) => d.name).join(", ") || "Nobody",
      noTrusted: !letIn.length,
      trusted: letIn.map((d) => {
        const visit = LOG.find((entry) => entry.kind === "visit" && entry.device === d.id);
        return {
          ...picture(d.os, d.near ? "lit" : "dark", c, 30),
          name: d.name,
          may: d.may,
          seen: visit
            ? `Last here ${visit.day.replace("Today", "today")} at ${visit.time}`
            : "Never used",
          ask: () => set({ askAgain: [...state.askAgain, d.id] }),
        };
      }),

      now: device
        ? this.shownDevice(c, device, guest, canHost && letIn.includes(device), visits)
        : {},
      ...this.activity(c, guests, set),
      hasFiles: props.files ?? false,
      files: TRANSFERS,

      on: {
        start: toggle(state.start, flip("start"), c),
        sound: toggle(state.sound, flip("sound"), c),
        clipboard: toggle(state.clipboard, flip("clipboard"), c),
        files: toggle(state.files, flip("files"), c),
      },
      theme: state.theme,
      themes: THEMES,
      pickTheme: (event) => set({ theme: event.target.value }),
      update: props.update ?? false,
      upToDate: !(props.update ?? false),

      close: () => set({ dialog: "" }),
      asking: state.dialog === "ask",
      caller: picture("windows", "lit", c, 40),
      offers: Object.entries(OFFERS).map(([name, label]) => ({
        label,
        on: state[name],
        flip: flip(name),
      })),
      remember: state.remember,
      flipRemember: flip("remember"),

      settingPassword: state.dialog === "password",
      onWindows: here.os === "windows",
      early: state.early,
      flipEarly: flip("early"),
      password: state.password,
      repeat: state.repeat,
      problem: state.problem,
      typePassword: (event) => set({ password: event.target.value, problem: "" }),
      typeRepeat: (event) => set({ repeat: event.target.value, problem: "" }),
      savePassword: () => {
        const problem = passwordProblem(state.password, state.repeat);
        set(problem ? { problem } : { ...PASSWORD_DONE, passwordSet: true, dialog: "" });
      },
      cancelPassword: () =>
        set({ ...PASSWORD_DONE, access: state.before || state.access, dialog: "" }),

      forgetting: state.dialog === "forget",
      askForget: () => set({ dialog: "forget" }),
      forget: () =>
        set({
          forgotten: [...state.forgotten, state.open],
          open: canHost ? "self" : "front",
          dialog: "",
        }),
    };
  }

  // The other device whose page is open, connected or not.
  shownDevice(c, d, guest, trusted, visits) {
    const place = guest
      ? "connected since " + guest.since
      : d.near
        ? "on your network now"
        : "not on your network";
    return {
      ...picture(d.os, guest ? "live" : d.near ? "lit" : "dark", c, 40),
      name: d.name,
      code: d.code,
      addr: d.addr,
      last: d.last,
      about: `${SYSTEMS[d.os]}, ${place}`,
      rule: trusted ? "Let in without asking" : "Asks you each time",
      trusted,
      saved: !trusted && !!d.when,
      askAgain: () => this.setState({ askAgain: [...this.state.askAgain, d.id] }),
      visited: visits.length > 0,
      visits: visits
        .slice(0, 4)
        .map((entry) => ({ at: `${entry.day} ${entry.time}`, note: entry.note, long: entry.long })),
    };
  }

  // The chart, the last visits, and the whole log.
  activity(c, guests, set) {
    const { day, filter } = this.state;
    const longest = Math.max(...Object.values(MINUTES));
    const connected = [...guests].reverse().map((g) => ({
      at: "Today " + g.since,
      who: g.name,
      long: "Connected",
      color: c.ink,
    }));
    const past = LOG.filter(
      (entry) =>
        entry.kind === "failed" ||
        (entry.kind === "visit" && !(guests.length && entry.day === "Today")),
    ).map((entry) => ({
      at: `${entry.day} ${entry.time}`,
      who: entry.who,
      long: entry.long || entry.note,
      color: entry.kind === "failed" ? c.danger : c.ink,
    }));
    const shown = LOG.filter(
      (entry) =>
        filter === "all" ||
        entry.kind === filter ||
        (filter === "change" && entry.kind === "trusted"),
    );
    return {
      dayText:
        day === null
          ? "Time connected each day. Longest: 1 h 5 min."
          : `${day}: ${MINUTES[day] ? MINUTES[day] + " min" : "no visits"}`,
      days: Object.entries(MINUTES).map(([name, minutes]) => ({
        height: Math.max((minutes / longest) * 40, 2) + "px",
        corners: minutes ? "4px 4px 0 0" : "0",
        color: !minutes ? c.rest : day === name ? c.lit : mix(c.group, c.lit, 0.6),
        show: () => set({ day: name }),
        hide: () => set({ day: null }),
      })),
      visits: [...connected, ...past].slice(0, 3),
      filters: Object.entries(LOG_FILTERS).map(([id, label]) => ({
        label,
        on: filter === id,
        bg: filter === id ? c.button : "transparent",
        pick: () => set({ filter: id }),
      })),
      noLog: !shown.length,
      log: shown.map((entry) => ({
        ...entry,
        at: `${entry.day} ${entry.time}`,
        what: LOG_KINDS[entry.kind],
        color: entry.kind === "failed" ? c.danger : c.ink,
      })),
    };
  }
}
