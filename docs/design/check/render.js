// Draws the screens and reports what does not fit or cannot be read (see look.js).
//
//   node docs/design/check/render.js                    every screen at its own size
//   node docs/design/check/render.js --brands           in every company's brand, light and dark
//   node docs/design/check/render.js --small            in the smallest window and on a small phone
//   node docs/design/check/render.js --long             the same with the longest names of devices
//   node docs/design/check/render.js Computer --brands  only screens with this in their name
//
// Without an option, or with a name, it also puts pictures into docs/design/build/pictures.
// Build first (src/make.py). It needs Playwright with Chromium, which the cloud container has.

const fs = require("fs");
const os = require("os");
const path = require("path");
const { chromium } = require("playwright");
const { look, NEVER_SAY } = require("./look");
const { BUILD, PHONE, boards, files, isPhone, open, smallestTarget } = require("./screens");

const PICTURES = path.join(BUILD, "pictures");
const SMALL_WINDOW = { width: 900, height: 520 };
const SMALL_SESSION = { width: 800, height: 420 };
const SMALL_PHONE = { width: 360, height: 640 };

const words = process.argv.slice(2);
const allBrands = words.includes("--brands");
const longNames = words.includes("--long");
const small = longNames || words.includes("--small");
const name = words.find((word) => !word.startsWith("--")) || "";
const keepsPictures = !!name || !words.length;

const replaceEverywhere = (old, change) => {
  const found = Object.keys(files).filter((file) => files[file].includes(old));
  if (!found.length) throw new Error(`render.js looks for ${old}, which is not there any more`);
  for (const file of found) files[file] = files[file].replaceAll(old, change);
};

// A device name may have 64 characters, with or without spaces.
const LONG_NAMES = {
  "Front desk PC": "Reception front desk computer on the ground floor, by the window",
  "Home office": "HOMEOFFICEWORKSTATIONWITHOUTANYSPACESINITSNAMEFROMTHEFACTORY0001",
  "Ana’s laptop": "DESKTOP-ACCOUNTING-DEPARTMENT-FINANCE-LAPTOP-OF-ANA-BERGSTROM-02",
};
if (longNames) {
  for (const [short, long] of Object.entries(LONG_NAMES)) {
    replaceEverywhere(`"${short}"`, `"${long}"`);
  }
}
// The phone screens have a fixed size, so for a small phone it is changed in the files.
if (small) {
  replaceEverywhere(PHONE.width + "px", SMALL_PHONE.width + "px");
  replaceEverywhere(PHONE.height + "px", SMALL_PHONE.height + "px");
}

const source = (file) => fs.readFileSync(path.join(__dirname, "../src", file), "utf8");
const companies = new Function(
  source("logos.js") + source("brand.js") + "return Object.keys(COMPANIES);",
)();
// One more company, which gave nothing but its name.
const NAME_ONLY = "Tallow & Wick";
if (allBrands) {
  companies.push(NAME_ONLY);
  replaceEverywhere("const COMPANIES = {", `const COMPANIES = { "${NAME_ONLY}": {},`);
}

const turned = ({ width, height }) => ({ width: height, height: width });

// Everything to draw: each screen once, or once for every company in light and in dark.
function drawings() {
  const list = [];
  for (const [file, board] of Object.entries(boards)) {
    if (!file.includes(name)) continue;
    let size = { width: board.w, height: board.h };
    if (small && !isPhone(file)) size = file.includes("Session") ? SMALL_SESSION : SMALL_WINDOW;
    if (small && isPhone(file)) size = board.w > board.h ? turned(SMALL_PHONE) : SMALL_PHONE;
    const drawing = { file, size, frame: small ? null : board.h, props: {} };
    if (!allBrands) list.push(drawing);
    else if (board.page !== "branding") {
      for (const brand of companies) {
        for (const dark of [false, true]) list.push({ ...drawing, props: { brand, dark } });
      }
    }
  }
  return list;
}

const titleOf = ({ file, props }) =>
  [file.replace(".dc.html", ""), props.brand, props.dark && "dark"].filter(Boolean).join(", ");

async function draw(page, drawing) {
  const { file, size, frame, props } = drawing;
  const errors = [];
  const onError = (error) => errors.push(String(error).slice(0, 200));
  page.on("pageerror", onError);
  await page.setViewportSize(size);
  await open(page, file, props);
  const isOther = (props.brand || "CrossDesk") !== "CrossDesk";
  const notes = await page.evaluate(look, {
    frame,
    smallestTarget: smallestTarget(file),
    mayShorten: longNames,
    neverSay: isOther ? `${NEVER_SAY}|CrossDesk` : NEVER_SAY,
  });
  if (keepsPictures) {
    await page.screenshot({ path: path.join(PICTURES, titleOf(drawing) + ".png") });
  }
  page.off("pageerror", onError);
  return [...errors, ...notes];
}

async function main() {
  fs.mkdirSync(PICTURES, { recursive: true });
  const waiting = drawings();
  const total = waiting.length;
  let problems = 0;
  const browser = await chromium.launch();
  const worker = async () => {
    const page = await browser.newPage();
    for (let next = waiting.shift(); next; next = waiting.shift()) {
      const notes = await draw(page, next);
      if (!notes.length) continue;
      problems += 1;
      console.log(`${titleOf(next)}: ${notes.join("; ")}`);
    }
  };
  await Promise.all(Array.from({ length: Math.min(24, os.cpus().length * 4) }, worker));
  await browser.close();
  console.log(`render ${words.join(" ")}: ${total} drawings, ${problems || "none"} with problems`);
  process.exitCode = problems ? 1 : 0;
}

main();
