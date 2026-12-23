// Clicks through the screens, and reports what does not happen and what does not fit or cannot be
// read on the way (see look.js).
//
//   node docs/design/check/clicks.js
//
// Steps: "click", "type" and "choose" do something; "see" and "gone" say what must be there after
// it. Targets are Playwright selectors. When you change what a screen does, change its steps here.

const fs = require("fs");
const path = require("path");
const { chromium } = require("playwright");
const { look, NEVER_SAY } = require("./look");
const { PHONE, isPhone, open, smallestTarget } = require("./screens");

const FIND = 'input[aria-label="Connect to name, ID or address"]';
const WHO = 'select[aria-label="Who can connect"]';
const PASSWORD = "input[type=password] >> nth=0";
const REPEAT = "input[type=password] >> nth=1";
const BACK = 'button[aria-label="Back"]';
/** The mouse pointer in the picture of the other computer. */
const POINTER = 'section[aria-label^="The screen of"] > svg';
const button = (text) => `button:has-text("${text}")`;
const title = (text) => `h1:has-text("${text}")`;

const TESTS = [
  {
    name: "people who are connected",
    app: "Main",
    values: { people: 4 },
    steps: [
      ["click", button("Front desk PC")],
      ["see", title("Front desk PC")],
      ["see", "text=connected since 10:02"],
      ["see", "text=What it can do now"],
      ["click", 'button[aria-label="End the session with Front desk PC"]'],
      ["see", title("Studio workstation")],
      ["see", 'button[aria-label="End the session with Home office"]'],
      ["click", "text=End all"],
      ["gone", "text=Connected now"],
    ],
  },
  {
    name: "who can connect",
    app: "Main",
    steps: [
      ["choose", WHO, "only"],
      ["see", "text=Password for this computer"],
      ["gone", "text=Connect before anyone signs in"],
      ["click", button("Cancel")],
      ["see", "text=You are asked each time"],
      ["choose", WHO, "only"],
      ["type", PASSWORD, "short"],
      ["click", button("Save password")],
      ["see", "text=Use at least 8 characters."],
      ["type", PASSWORD, "long enough"],
      ["type", REPEAT, "something else"],
      ["click", button("Save password")],
      ["see", "text=The two passwords are different."],
      ["type", REPEAT, "long enough"],
      ["click", button("Save password")],
      ["gone", "text=Password for this computer"],
      ["see", "text=They need the password"],
      ["choose", WHO, "password"],
      ["gone", "text=Password for this computer"],
      ["click", button("Show")],
      ["see", title("Let in without asking")],
      ["click", button("Make it ask")],
      ["click", button("Make it ask")],
      ["see", "text=Everyone is asked"],
    ],
  },
  {
    name: "devices, activity and settings",
    app: "Main",
    steps: [
      ["click", button("Copy")],
      ["see", "text=Copied"],
      ["click", button("Warehouse till")],
      ["click", button("Forget this device…")],
      ["see", "text=Forget Warehouse till?"],
      ["click", `${button("Forget")} >> nth=-1`],
      ["gone", button("Warehouse till")],
      ["click", button("Meeting room")],
      ["click", button("Forget this device…")],
      ["click", `${button("Forget")} >> nth=-1`],
      ["click", button("Meeting room")],
      ["see", "text=Never"],
      ["click", button("Copy")],
      ["see", "text=Copied"],
      ["click", button("Priya’s Pixel")],
      ["gone", "text=Copied"],
      ["gone", "text=Forget this device"],
      ["type", FIND, "zzz"],
      ["see", "text=No saved device matches"],
      ["type", FIND, "R7WD"],
      ["see", button("Priya’s Pixel")],
      ["type", FIND, ""],
      ["click", button("Studio workstation")],
      ["click", "text=All activity"],
      ["see", 'td:has-text("Settings changed")'],
      ["click", button("Failed sign-ins")],
      ["gone", 'td:has-text("Settings changed")'],
      ["see", 'td:has-text("203.0.113.77")'],
      ["click", button("Settings")],
      ["see", "text=Every change works at once"],
    ],
  },
  {
    name: "a version that only gets help",
    app: "Main",
    values: { can: "help" },
    steps: [
      ["see", "text=Your ID"],
      ["gone", FIND],
      ["gone", button("Front desk PC")],
    ],
  },
  {
    name: "a version that only connects to others",
    app: "Main",
    values: { can: "connect" },
    steps: [
      ["see", title("Front desk PC")],
      ["gone", "text=/this computer/i"],
      ["gone", "text=When it connects to you"],
      ["click", button("Settings")],
      ["see", "text=Theme"],
      ["gone", "text=Port"],
    ],
  },
  {
    name: "someone asks",
    app: "Asks",
    steps: [
      ["see", "text=418 902"],
      ["click", 'label:has-text("Send and receive files")'],
      ["click", button("Decline")],
      ["gone", "text=418 902"],
    ],
  },
  {
    name: "the password on Windows",
    app: "Password",
    steps: [["see", "text=Connect before anyone signs in to Windows"]],
  },
  {
    name: "a session",
    app: "Session",
    steps: [
      ["click", button("View")],
      ["click", button("Sharp text")],
      ["see", 'button[aria-checked="true"]:has-text("Sharp text")'],
      ["see", POINTER],
      ["click", button("Hide")],
      ["see", 'button[aria-checked="true"]:has-text("Hide")'],
      ["gone", POINTER],
      ["click", button("Keys")],
      ["click", "text=Task Manager"],
      ["gone", "text=Task Manager"],
      ["see", 'button[aria-pressed="true"]:has-text("Sound")'],
      ["click", button("Sound")],
      ["see", 'button[aria-pressed="false"]:has-text("Sound")'],
      ["click", button("Full screen")],
      ["click", button("Keep")],
      ["see", 'button[aria-pressed="true"]:has-text("Keep")'],
      ["click", button("Leave full screen")],
      ["click", button("Disconnect")],
      ["see", "text=Session ended"],
      ["click", button("Connect again")],
      ["see", "text=Waiting for someone"],
      ["type", PASSWORD, "a password"],
      ["click", "form button"],
      ["see", "text=Visitor book"],
    ],
  },
  ...["Main", "Session"].map((app) => ({
    name: `the title bar of ${app}`,
    app,
    steps: [
      ["click", 'button[aria-label="Maximise"]'],
      ["click", 'button[aria-label="Restore"]'],
      ["see", 'button[aria-label="Maximise"]'],
      ["click", 'button[aria-label="Close"]'],
      ["see", 'button[aria-label="Close"][style*="background: #C42B1C"]'],
      ["click", 'button[aria-label="Maximise"]'],
      ["gone", 'button[aria-label="Close"][style*="background: #C42B1C"]'],
    ],
  })),
  {
    name: "a phone with visitors",
    app: "Phone",
    values: { people: 3 },
    steps: [
      ["click", button("3 connected")],
      ["click", button("Studio workstation")],
      ["see", "text=What it can do now"],
      ["see", "text=3 connected"],
      ["click", button("End session")],
      ["see", "text=2 connected"],
      ["click", button("Who can connect")],
      ["click", 'label:has-text("Only with a password")'],
      ["see", "text=Password for this phone"],
      ["click", button("Save")],
      ["see", "text=Use at least 8 characters."],
      ["click", button("Cancel")],
      ["gone", "text=Change the password"],
      ["click", 'label:has-text("Only with a password")'],
      ["type", PASSWORD, "long enough"],
      ["type", REPEAT, "long enough"],
      ["click", button("Save")],
      ["see", "text=Change the password"],
      ["click", button("Open Accessibility settings")],
      ["gone", "text=Others can only watch"],
      ["click", button("Make it ask")],
      ["see", "text=Everyone is asked"],
      ["click", 'label:has-text("Your ID stops working")'],
      ["gone", "text=Change the password"],
      ["click", BACK],
      ["click", 'button[aria-label="Settings"]'],
      ["click", button("Activity")],
      ["see", "text=Yesterday"],
      ["click", BACK],
      ["see", title("Settings")],
    ],
  },
  {
    name: "people stay in sight during a session on a phone",
    app: "Phone",
    values: { people: 4 },
    steps: [
      ["see", button("End all")],
      ["click", button("Meeting room")],
      ["click", button("Connect")],
      ["see", "text=4 connected"],
      ["click", button("Connect")],
      ["click", 'button[aria-label="4 connected to this phone"]'],
      ["click", 'button[aria-label="End the session with Home office"]'],
      ["see", 'button[aria-label="3 connected to this phone"]'],
      ["click", button("End all")],
      ["gone", "text=Connected to this phone"],
      ["gone", 'button[aria-label*="connected to this phone"]'],
      ["see", button("Disconnect")],
    ],
  },
  {
    name: "devices on a phone",
    app: "Phone",
    steps: [
      ["click", button("Copy")],
      ["see", "text=Copied"],
      ["click", button("Meeting room")],
      ["gone", "text=Copied"],
      ["click", button("Forget this device…")],
      ["see", "text=Forget Meeting room?"],
      ["click", button("Cancel")],
      ["gone", "text=Forget Meeting room?"],
      ["click", button("Forget this device…")],
      ["click", `${button("Forget")} >> nth=-1`],
      ["click", button("Meeting room")],
      ["see", "text=Never"],
      ["gone", button("Forget this device…")],
      ["click", BACK],
      ["click", button("Warehouse till")],
      ["click", button("Forget this device…")],
      ["click", `${button("Forget")} >> nth=-1`],
      ["gone", button("Warehouse till")],
    ],
  },
  {
    name: "a session on a phone",
    app: "Phone",
    steps: [
      ["click", button("Meeting room")],
      ["click", button("Connect")],
      ["see", "text=Waiting for someone at Meeting room"],
      ["click", button("Connect")],
      ["click", button("Keys")],
      ["click", button("Shift")],
      ["see", 'button[aria-pressed="true"]:has-text("Shift")'],
      ["click", button("Fit")],
      ["see", button("Zoom in")],
      ["click", button("More")],
      ["choose", 'select[aria-label="Quality"]', "Sharp text"],
      ["click", 'label:has-text("Show the other mouse pointer")'],
      ["see", 'label:has-text("Show the other mouse pointer") input:not(:checked)'],
      ["click", button("Done")],
      ["click", button("Disconnect")],
      ["see", "text=You were connected to Meeting room"],
    ],
  },
  {
    name: "a computer without a sound output",
    app: "Session-No-Sound",
    steps: [
      ["see", "text=No sound"],
      ["gone", 'button[aria-pressed]:has-text("Sound")'],
      ["see", button("Clipboard")],
    ],
  },
  {
    name: "a phone held sideways",
    app: "Phone",
    values: { people: 2, sideways: true },
    steps: [
      ["see", "text=2 connected"],
      ["click", button("Meeting room")],
      ["click", button("Connect")],
      ["click", button("Connect")],
      ["click", 'button[aria-label="2 connected to this phone"]'],
      ["click", button("Close")],
      ["click", button("Keys")],
      ["see", button("Ctrl")],
      ["click", button("Zoom in")],
      ["see", button("Fit")],
      ["click", button("More")],
      ["see", "text=Code 418 902"],
      ["click", button("Done")],
      ["click", button("Disconnect")],
      ["see", "text=You were connected to Meeting room"],
      ["click", button("Close")],
      ["click", 'button[aria-label="Settings"]'],
      ["see", title("Settings")],
    ],
  },
  {
    name: "an iPhone, which cannot be shared",
    app: "iPhone",
    steps: [
      ["gone", "text=This phone’s ID"],
      ["click", 'button[aria-label="Settings"]'],
      ["gone", "text=Sharing"],
      ["see", "text=not share this screen"],
    ],
  },
  {
    name: "the tray menu",
    app: "Tray",
    values: { people: 3 },
    steps: [
      ["click", button("End session with Ana’s laptop")],
      ["gone", button("End session with Ana’s laptop")],
      ["click", button("End all sessions")],
      ["gone", "text=End session"],
      ["see", "text=is running"],
    ],
  },
  {
    name: "Android did not allow sharing",
    app: "Phone-Refused",
    steps: [
      ["see", "text=Android did not allow it"],
      ["gone", "text=Others can only watch"],
      ["click", 'label:has-text("Anyone I allow") >> nth=0'],
      ["gone", "text=Android did not allow it"],
    ],
  },
  {
    name: "Android did not allow the sound",
    app: "Phone-Sound-Refused",
    steps: [
      ["see", "text=Android did not allow it"],
      ["click", button("Open Android’s settings")],
      ["gone", "text=Android did not allow it"],
    ],
  },
  {
    name: "only watching, on a phone",
    app: "Phone-Watching",
    steps: [
      ["see", "text=Only watching"],
      ["gone", button("Keyboard")],
      ["click", button("More")],
      ["gone", "text=Task Manager"],
      ["see", 'label:has-text("Sound")'],
      ["see", 'select[aria-label="Quality"]'],
      ["gone", "text=Show the other mouse pointer"],
    ],
  },
  {
    name: "Android stopped sharing",
    app: "Phone-Notices",
    values: { stopped: true },
    steps: [
      ["see", "text=Nobody can connect any more"],
      ["gone", button("End")],
    ],
  },
  {
    name: "the notices of a phone",
    app: "Phone-Notices",
    values: { people: 2 },
    steps: [
      ["see", "text=2 connected"],
      ["click", button("End all")],
      ["see", "text=Others can reach this phone"],
    ],
  },
  {
    name: "the tray of a company without a logo",
    app: "Tray",
    values: { people: 0, mark: "" },
    steps: [["see", "text=is running"]],
  },
  {
    name: "the brand page",
    app: "Brand",
    steps: [
      ["see", 'pre:has-text("Barlow Condensed")'],
      ["click", button("CrossDesk")],
      ["gone", 'pre:has-text("Barlow")'],
      ["type", "input[type=text] >> nth=0", "Acme & Sons"],
      ["see", 'pre:has-text("Acme & Sons")'],
      ["choose", "select >> nth=0", "own"],
      ["see", 'input[aria-label="Frame colour"]'],
      ["click", button("Quillmoor College")],
      ["see", 'pre:has-text("Source Serif 4")'],
      ["click", 'button[aria-label="No logo"]'],
      ["gone", 'pre:has-text("logo")'],
    ],
  },
];

// Every message before and after a session, in the window and on a phone with visitors.
const words = fs.readFileSync(path.join(__dirname, "../src/words.js"), "utf8");
for (const message of new Function(words + "return Object.keys(NOTES);")()) {
  TESTS.push(
    {
      name: `the message "${message}"`,
      app: "Session",
      values: { state: message },
      steps: [["see", "main h2"]],
    },
    {
      name: `the message "${message}" on a phone`,
      app: "Phone",
      values: { screen: message, people: 3 },
      steps: [["see", "main h1"]],
    },
  );
}

async function run(browser, { name, app, values = {}, steps }) {
  const file = app + ".dc.html";
  let viewport = isPhone(file) ? PHONE : { width: 1280, height: 900 };
  if (values.sideways) viewport = { width: PHONE.height, height: PHONE.width };
  const page = await browser.newPage({ viewport });
  page.setDefaultTimeout(3000);
  await open(page, file, values);
  const rules = { smallestTarget: smallestTarget(file), neverSay: NEVER_SAY };
  let step;
  try {
    for (step of steps) {
      const [action, selector, text] = step;
      const target = page.locator("#app").locator(selector).first();
      if (action === "click") await target.click();
      if (action === "type") {
        await target.fill("");
        await target.pressSequentially(text);
      }
      if (action === "choose") await target.selectOption(text);
      if (action === "see") await target.waitFor({ state: "visible" });
      if (action === "gone") await target.waitFor({ state: "hidden" });
      const notes = await page.evaluate(look, rules);
      if (!notes.length) continue;
      console.log(`${name}, after ${step.join(" ")}: ${notes.join("; ")}`);
      return false;
    }
    return true;
  } catch (error) {
    console.log(`${name}: ${step.join(" ")}: ${String(error).split("\n")[0]}`);
    return false;
  } finally {
    await page.close();
  }
}

async function main() {
  const browser = await chromium.launch();
  const results = await Promise.all(TESTS.map((test) => run(browser, test)));
  await browser.close();
  const failed = results.filter((passed) => !passed).length;
  console.log(`clicks: ${TESTS.length} tests, ${failed || "none"} failed`);
  process.exitCode = failed ? 1 : 0;
}

main();
