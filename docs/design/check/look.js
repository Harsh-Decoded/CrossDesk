// Says what is wrong with the screen that is shown now: text that is cut, sticks out or cannot be
// read, buttons that are too small, missing values and wrong words.
//
//   const notes = await page.evaluate(look, { frame, smallestTarget, mayShorten, neverSay })
//
//   frame           how high the screen may be, or null
//   smallestTarget  how high a button must be at least
//   mayShorten      true if a long name may end in "…"
//   neverSay        a pattern of words that must not appear
//
// It runs inside the page, so it cannot use anything from outside itself.

function look({ frame, smallestTarget, mayShorten, neverSay }) {
  const app = document.getElementById("app");
  const notes = new Set();
  const quote = (element) => {
    const text = element.textContent.trim() || element.getAttribute("aria-label");
    return `"${(text || element.tagName).slice(0, 40)}"`;
  };
  const parents = (element) => {
    const list = [];
    for (let e = element; e && e !== app; e = e.parentElement) list.push(e);
    return list;
  };

  // How well two colours can be told apart (WCAG contrast ratio).
  const numbers = (color) => color.match(/[\d.]+/g).map(Number);
  const brightness = (color) => {
    const [r, g, b] = color
      .slice(0, 3)
      .map((value) => value / 255)
      .map((value) => (value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const ratio = (...colors) => {
    const [low, high] = colors.map(brightness).sort((a, b) => a - b);
    return (high + 0.05) / (low + 0.05);
  };
  const isSolid = ([, , , strength = 1]) => strength === 1;
  const fillOf = (element) => numbers(getComputedStyle(element).backgroundColor);
  const groundOf = (element) => parents(element).map(fillOf).find(isSolid) || [255, 255, 255];

  // The part of a parent that hides what does not fit, if this element reaches out of it.
  const isHidden = (element, box) => {
    for (const parent of parents(element).slice(1)) {
      const { overflowY } = getComputedStyle(parent);
      if (["auto", "scroll"].includes(overflowY)) return false; // it can be scrolled into view
      if (overflowY !== "hidden") continue;
      const edge = parent.getBoundingClientRect();
      return box.bottom > edge.bottom + 1 || box.top < edge.top - 1;
    }
    return false;
  };

  // The picture of another program, a list that scrolls sideways, and a preview are free.
  const free = '[aria-label^="The screen of"], [aria-label="Extra keys"], [inert]';
  const words = [];
  for (const element of app.querySelectorAll("*")) {
    const box = element.getBoundingClientRect();
    if (!box.width || !box.height || element.closest(free)) continue;
    words.push(element.getAttribute("aria-label") || "");
    if (box.right > innerWidth + 1 || box.left < -1) notes.add(`sticks out: ${quote(element)}`);
    if (isHidden(element, box)) notes.add(`does not fit: ${quote(element)}`);

    const isTarget = element.matches("button, a, select, label");
    if (isTarget && box.height < smallestTarget)
      notes.add(`only ${Math.round(box.height)} pixels high: ${quote(element)}`);

    const isField = element.matches("input[type=text], input[type=password]");
    if (isField && isSolid(fillOf(element))) {
      const difference = ratio(fillOf(element), groundOf(element.parentElement));
      if (difference < 1.05) notes.add(`a field that cannot be seen: ${quote(element)}`);
    }

    const text = [...element.childNodes]
      .filter((node) => node.nodeType === Node.TEXT_NODE)
      .map((node) => node.nodeValue.trim())
      .join(" ")
      .trim();
    if (!text || element.closest("svg")) continue;
    words.push(text);
    const isCut = element.clientWidth && element.scrollWidth > element.clientWidth + 1;
    const isHint = element.closest('[aria-hidden="true"]');
    if (isCut && !isHint && !mayShorten) notes.add(`cut: ${quote(element)}`);
    const isFaded = parents(element).some((e) => getComputedStyle(e).opacity < 1); // on purpose
    const contrast = ratio(numbers(getComputedStyle(element).color), groundOf(element));
    if (!isFaded && contrast < 4.5)
      notes.add(`contrast only ${contrast.toFixed(1)}: ${quote(element)}`);
  }

  for (const [word] of words.join("\n").matchAll(new RegExp(neverSay, "gi")))
    notes.add(`says "${word}"`);
  const height = document.documentElement.scrollHeight;
  if (frame && height > frame + 1) notes.add(`${height} high in a frame of ${frame}`);
  for (const gap of window.__problems) notes.add(`no value for {{ ${gap} }}`);
  return [...notes].slice(0, 6);
}

// Technical words that people should not have to understand, and signs that stand for words
// (DESIGN.md, sections 4 and 8).
const NEVER_SAY = "\\b(host|viewer|peer|fingerprint|handshake|protocol|token)s?\\b|[·→—]";

module.exports = { look, NEVER_SAY };
