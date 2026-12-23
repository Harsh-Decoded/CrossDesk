// Sample data for the screens. The app can know all of it: see "Data" in DESIGN.md.

const HERE = {
  id: "self",
  name: "Studio workstation",
  os: "linux",
  near: true,
  code: "K7QM-2XAD-4FTR",
  addr: "192.168.1.24:46464",
};

// near: on your network now.
// when, last: the last time you connected to it, short for lists and long for its page. A device
// without it is not saved: it only happens to be on the network.
// may: only for devices that are let in without asking, what they can do.
const DEVICES = [
  {
    id: "front",
    name: "Front desk PC",
    os: "windows",
    near: true,
    code: "M2PL-6QHT-ZX4C",
    addr: "192.168.1.31",
    when: "08:40",
    last: "Today at 08:40",
  },
  {
    id: "room",
    name: "Meeting room",
    os: "windows",
    near: true,
    code: "MR5T-2BQX-7VLA",
    addr: "192.168.1.40",
    when: "Mon",
    last: "Monday at 15:22",
  },
  {
    id: "pack",
    name: "Packing bench",
    os: "linux",
    near: true,
    code: "T6KD-P3NQ-2HWA",
    addr: "192.168.1.63",
    when: "16 Dec",
    last: "16 December at 11:05",
  },
  {
    id: "pixel",
    name: "Priya’s Pixel",
    os: "android",
    near: true,
    code: "R7WD-3KUE-5BNA",
    addr: "192.168.1.52",
    when: "",
    last: "Never",
  },
  {
    id: "home",
    name: "Home office",
    os: "windows",
    near: false,
    code: "J3NB-6YFA-2QPS",
    addr: "203.0.113.24",
    when: "Mon",
    last: "Monday at 19:10",
    may: "See, hear, control and files",
  },
  {
    id: "ana",
    name: "Ana’s laptop",
    os: "linux",
    near: false,
    code: "C4TX-QW3R-5LDM",
    addr: "192.168.1.77",
    when: "9 Dec",
    last: "9 December at 14:30",
    may: "See, hear, control and clipboard",
  },
  {
    id: "till",
    name: "Warehouse till",
    os: "windows",
    near: false,
    code: "W4RH-7T2L-QK5D",
    addr: "203.0.113.90",
    when: "18 Dec",
    last: "18 December at 08:02",
  },
  {
    id: "karim",
    name: "Karim’s PC",
    os: "windows",
    near: false,
    code: "XV4B-7MEJ-QR3S",
    addr: "203.0.113.131",
    when: "4 Dec",
    last: "4 December at 10:15",
  },
];

// This computer as others see it in their list.
const STUDIO = {
  ...HERE,
  id: "studio",
  addr: "192.168.1.24",
  when: "08:15",
  last: "Today at 08:15",
};

// What happened on this computer, newest first.
// prettier-ignore
const LOG = [
  // day,       time,    kind,      who,             device,  note,                              how long
  ["Today",     "09:14", "visit",   "Ana’s laptop",  "ana",   "See, hear and control, without asking", "27 min"],
  ["Yesterday", "17:52", "failed",  "203.0.113.77",  "",      "Wrong password",                  ""],
  ["Yesterday", "11:22", "file",    "Front desk PC", "front", "84 KB",                           ""],
  ["Yesterday", "11:20", "visit",   "Front desk PC", "front", "See and control, you allowed it", "4 min"],
  ["18 Dec",    "16:03", "visit",   "Ana’s laptop",  "ana",   "See and control, without asking", "1 h 5 min"],
  ["17 Dec",    "10:41", "visit",   "Karim’s PC",    "karim", "See only, you allowed it",        "12 min"],
  ["16 Dec",    "13:30", "visit",   "Ana’s laptop",  "ana",   "See and control, without asking", "22 min"],
  ["15 Dec",    "09:05", "visit",   "Front desk PC", "front", "See only, you allowed it",        "9 min"],
  ["14 Dec",    "14:12", "visit",   "Ana’s laptop",  "ana",   "See and control, without asking", "41 min"],
  ["14 Dec",    "13:55", "change",  "You",           "",      "Who can connect",                 ""],
  ["11 Dec",    "16:20", "visit",   "Meeting room",  "room",  "See only, you allowed it",        "6 min"],
  ["10 Dec",    "11:31", "visit",   "Ana’s laptop",  "ana",   "See and control, without asking", "18 min"],
  ["2 Dec",     "10:12", "trusted", "Ana’s laptop",  "ana",   "Let in without asking",           ""],
].map(([day, time, kind, who, device, note, long]) => ({ day, time, kind, who, device, note, long }));

// Minutes connected on each of the last fourteen days: the visits above, added up.
// prettier-ignore
const MINUTES = {
  "9 Dec": 0, "10 Dec": 18, "11 Dec": 6, "12 Dec": 0, "13 Dec": 0, "14 Dec": 41, "15 Dec": 9,
  "16 Dec": 22, "17 Dec": 12, "18 Dec": 65, "19 Dec": 0, "20 Dec": 0, "21 Dec": 4, "Today": 27,
};

// People connected right now. The app allows four at the same time.
const GUESTS = [
  {
    id: "ana",
    since: "09:14",
    has: { sound: true, control: true, clipboard: true },
    how: "Without asking",
  },
  { id: "front", since: "10:02", has: {}, how: "You allowed it at 10:02" },
  { id: "pixel", since: "10:20", has: { sound: true }, how: "You allowed it at 10:20" },
  { id: "home", since: "10:31", has: { sound: true, control: true }, how: "Without asking" },
];
const PHONE_GUESTS = [
  { ...GUESTS[0], id: "studio" },
  { ...GUESTS[1], id: "ana" },
  { ...GUESTS[2], id: "front" },
  { ...GUESTS[3], id: "home" },
];

const SCREENS = ["Screen 1, 1920 × 1080", "Screen 2, 1280 × 1024"];

// The devices this one knows. A device that was forgotten stays in the list only while it is on
// the network, and is like new. On the first start every device is like that.
const knownDevices = (devices, forgotten) =>
  devices
    .filter((d) => d.near || !forgotten.includes(d.id))
    .map((d) => (forgotten.includes(d.id) ? { ...d, when: "", last: "Never", may: "" } : d));

// Who can connect: some choices need a password. The first time it is asked for, and `before` keeps
// the old choice in case the person cancels.
const needsPassword = (access) => ["password", "only"].includes(access);
const chooseAccess = (state, access) => {
  const asks = needsPassword(access) && !state.passwordSet;
  return { access, asks, before: asks ? state.access : "" };
};
const PASSWORD_DONE = { password: "", repeat: "", problem: "", before: "" };

// ---------------------------------------------------------------- values for the parts

// The small screen that stands for a device (device_picture in parts.py).
// state: "lit" is on your network now, "dark" is not seen now, "live" is connected to you.
const picture = (os, state, colors, size) => {
  const [lamp, glow] = {
    lit: [colors.lit, colors.onLit],
    dark: [colors.unlit, colors.onUnlit],
    live: [colors.live, colors.onLive],
  }[state];
  return {
    windows: os === "windows",
    linux: os === "linux",
    android: os === "android",
    iphone: os === "iphone",
    px: size + "px",
    lamp,
    glow,
  };
};

// An on/off switch (switch in parts.py).
const toggle = (on, flip, colors, big = false) => ({
  on,
  flip,
  x: on ? (big ? "22px" : "18px") : "2px",
  track: on ? colors.lit : colors.track,
  knob: on ? colors.onLit : colors.knob,
});

// The buttons of a window (window_buttons in parts.py).
const windowButtons = (state, set, colors) => ({
  isMaximised: !!state.maximised,
  isNormal: !state.maximised,
  flipMaximised: () => set({ maximised: !state.maximised }),
  closeBg: state.overClose ? colors.close : "transparent",
  closeInk: state.overClose ? colors.onClose : "inherit",
  enterClose: () => state.overClose || set({ overClose: true }),
  leaveClose: () => set({ overClose: false }),
});

// One row per connected person: who, what they can do, since when, and how to end it.
// `rights` names what can be switched on and off: { control: "Use the mouse and keyboard" }.
const connectedRows = (guests, devices, state, set, colors, rights, big = false) =>
  guests
    .filter((guest) => !state.gone.includes(guest.id))
    .map((guest) => {
      const device = devices.find((d) => d.id === guest.id);
      const has = { ...guest.has, ...state.rights[guest.id] };
      const change = (right) =>
        set({ rights: { ...state.rights, [guest.id]: { ...has, [right]: !has[right] } } });
      return {
        ...guest,
        device,
        controls: !!has.control,
        name: device.name,
        code: device.code,
        addr: device.addr,
        meta: `${has.control ? "Controls" : "Watches"}, since ${guest.since}`,
        endLabel: "End the session with " + device.name,
        end: () =>
          set({
            gone: [...state.gone, guest.id],
            open: state.open === guest.id ? "self" : state.open,
          }),
        rights: Object.entries(rights).map(([right, label]) => ({
          label,
          ...toggle(!!has[right], () => change(right), colors, big),
        })),
      };
    });

// "1 controls, 2 watch"
const crowdText = (rows) => {
  const controlling = rows.filter((row) => row.controls).length;
  const watching = rows.length - controlling;
  return [
    controlling && controlling + (controlling > 1 ? " control" : " controls"),
    watching && watching + (watching > 1 ? " watch" : " watches"),
  ]
    .filter(Boolean)
    .join(", ");
};
