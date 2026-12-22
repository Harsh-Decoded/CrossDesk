// The built screens, and how to open one in a plain browser. Used by render.js and clicks.js.

const fs = require("fs");
const path = require("path");

const BUILD = path.join(__dirname, "../build");
const EMPTY_PAGE =
  '<!doctype html><html lang="en"><head><meta charset="utf-8"></head>' +
  '<body><div id="app"></div></body></html>';

const files = Object.fromEntries(
  fs
    .readdirSync(BUILD)
    .filter((file) => file.endsWith(".dc.html"))
    .map((file) => [file, fs.readFileSync(path.join(BUILD, file), "utf8")]),
);
const { boards } = JSON.parse(fs.readFileSync(path.join(BUILD, "canvas.json"), "utf8"));

const PHONE = { width: 390, height: 844 };
const isPhone = (file) => [boards[file].w, boards[file].h].includes(PHONE.width);
// The smallest things people may have to hit: 44 for a finger, 24 for a mouse.
const smallestTarget = (file) => (isPhone(file) ? 44 : 24);

// Shows a screen and waits for its fonts, for example open(page, "Main.dc.html", { people: 3 }).
async function open(page, file, values = {}) {
  await page.setContent(EMPTY_PAGE);
  await page.evaluate((all) => (window.__FILES = all), files);
  await page.addScriptTag({ path: path.join(__dirname, "stand_in.js") });
  await page.evaluate(([start, props]) => window.__start(start, props), [file, values]);
  await page.evaluate(async () => {
    const styles = [...document.querySelectorAll("link[rel=stylesheet]")];
    const loaded = (link) => new Promise((done) => (link.onload = link.onerror = done));
    await Promise.all(styles.map((link) => link.sheet || loaded(link)));
    document.body.offsetHeight; // a layout, which asks for the fonts
    await document.fonts.ready;
  });
}

module.exports = { BUILD, PHONE, boards, files, isPhone, open, smallestTarget };
