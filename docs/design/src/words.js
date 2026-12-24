// Words that several screens share, so that one thing is said in one way everywhere.

const SYSTEMS = { windows: "Windows", linux: "Linux", android: "Android", iphone: "iPhone" };

// ---------------------------------------------------------------- before and after a session
// NAME is the other device, COMPANY this app, HERE "computer" or "phone".
//   code      show the code that both people must see
//   password  ask for the password, with these words above the field
//   again     the strong button
//   close     the quiet button, "Close" if nothing is given
//   forget    offer to forget the device
//   unseen    the device is not there or not the right one, so its picture is grey

const NOTES = {
  connecting: {
    title: "Connecting to NAME",
    text: "Finding it and checking that it is the right device.",
    busy: true,
    close: "Cancel",
  },
  waiting: {
    title: "Waiting for someone at NAME",
    text: "They were asked to let you in.",
    code: true,
    password: "Or type its password",
    close: "Cancel",
  },
  noanswer: {
    title: "Nobody answered",
    text: "Nobody at NAME allowed it within a minute.",
    password: "Or type its password",
    again: "Ask again",
  },
  declined: {
    title: "They said no",
    text: "Someone at NAME declined the request.",
    again: "Ask again",
  },
  password: {
    title: "That is not the password",
    text: "Check it and type it again.",
    password: "Password",
  },
  toomany: {
    title: "Too many wrong tries",
    text: "NAME takes no more for now. Wait a few minutes, then try again.",
    unseen: true,
  },
  unreachable: {
    title: "NAME cannot be reached",
    text: "Check that it is switched on and on the network, and that COMPANY runs there.",
    again: "Try again",
    unseen: true,
  },
  noscreen: {
    title: "NAME cannot share its screen",
    text: "Someone there has to sign in or allow screen sharing first.",
    again: "Try again",
    unseen: true,
  },
  version: {
    title: "The two apps do not match",
    text: "Update COMPANY here and on NAME, then connect again.",
    unseen: true,
  },
  removed: {
    title: "NAME asks again",
    text: "It no longer lets this HERE in without asking.",
    again: "Ask to connect",
  },
  different: {
    title: "This may not be NAME",
    text:
      "Another device answers at its address. If NAME was set up again, forget it and connect " +
      "anew. If not, do not connect.",
    forget: true,
    unseen: true,
  },
  notproven: {
    title: "This may not be NAME",
    text: "It does not know the password you typed. Do not connect until you know why.",
    unseen: true,
  },
  failed: {
    title: "The connection failed",
    text: "NAME sent something COMPANY could not read. If it happens again, update both.",
    again: "Try again",
    unseen: true,
  },
  ended: {
    title: "Session ended",
    text: "You were connected to NAME for 12 minutes.",
    again: "Connect again",
  },
  endedthere: {
    title: "Session ended",
    text: "NAME ended it after 12 minutes.",
    again: "Connect again",
  },
  lost: {
    title: "The connection was lost",
    text: "The network dropped. NAME ends the session by itself.",
    again: "Connect again",
    unseen: true,
  },
};

// One of these messages with its names filled in. Without a message everything in it is empty.
const noteAbout = (name, device, company, here) => {
  const note = NOTES[name] || {};
  const say = (text = "") =>
    text.replaceAll("NAME", device.name).replaceAll("COMPANY", company).replaceAll("HERE", here);
  return {
    title: say(note.title),
    text: say(note.text),
    busy: !!note.busy,
    code: !!note.code,
    password: note.password || "",
    again: note.again || "",
    first: !note.again, // then the button beside the password is the strong one
    close: note.close || "Close",
    forget: !!note.forget,
    unseen: !!note.unseen,
  };
};

// ---------------------------------------------------------------- during a session

const COMPUTER_KEYS = {
  "Security screen": "Ctrl Alt Del",
  "Task Manager": "Ctrl Shift Esc",
  "Switch windows": "Alt Tab",
  "Close window": "Alt F4",
  "Start menu": "Win",
  "Show desktop": "Win D",
  Lock: "Win L",
  "Print Screen": "PrtSc",
};
// On a phone there is no keyboard to press these with.
const KEYS_ON_A_PHONE = {
  Copy: "Ctrl C",
  Paste: "Ctrl V",
  "Paste files from this phone…": "",
  ...COMPUTER_KEYS,
};
const PHONE_KEYS = {
  Notifications: "",
  "Lock screen": "",
  "Take a screenshot": "",
  "Power menu": "",
};
const QUALITIES = ["Smooth motion", "Balanced", "Sharp text"];
// The mouse pointer of the computer that is seen. A phone has none, and who only watches needs it.
const THEIR_POINTER = "Other mouse pointer";

// ---------------------------------------------------------------- access, activity and settings

const ACCESS = [
  {
    id: "ask",
    label: "Anyone I allow",
    short: "You are asked each time",
    text: "You see who it is and choose what they can do",
  },
  {
    id: "password",
    label: "Anyone I allow, or with a password",
    short: "You are asked, unless they have the password",
    text: "The password works when nobody is here",
  },
  {
    id: "only",
    label: "Only with a password",
    short: "They need the password",
    text: "You are never asked, the password is enough",
  },
  {
    id: "none",
    label: "Nobody",
    short: "Nobody can connect",
    text: "Your ID stops working until you change this",
  },
];

// What is wrong with a new password, or nothing.
const passwordProblem = (password, repeat) => {
  if (password.length < 8) return "Use at least 8 characters.";
  return password === repeat ? "" : "The two passwords are different.";
};

const LOG_KINDS = {
  visit: "Visit",
  failed: "Failed sign-in",
  file: "File received",
  change: "Settings changed",
  trusted: "Allowed always",
};
const LOG_FILTERS = {
  all: "Everything",
  visit: "Visits",
  failed: "Failed sign-ins",
  file: "Files",
  change: "Changes",
};

const THEMES = [
  { id: "system", label: "Same as the system" },
  { id: "light", label: "Light" },
  { id: "dark", label: "Dark" },
];
