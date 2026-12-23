import { beforeAll, expect, it } from "vitest";

import { hideWebMenu } from "./hideWebMenu";

beforeAll(hideWebMenu);

/** Whether the web view may open its menu after a right click on the marked element. */
function opensMenu(html: string): boolean {
  document.body.innerHTML = html;
  const target = document.querySelector("[data-here]");
  return !!target?.dispatchEvent(
    new MouseEvent("contextmenu", { bubbles: true, cancelable: true }),
  );
}

it.each([
  ["the page", "<main data-here>Text</main>"],
  ["a button", "<button><span data-here>Copy</span></button>"],
  ["a list of choices", "<select data-here></select>"],
  ["a tick box", '<input type="checkbox" data-here>'],
])("a right click on %s opens no menu", (_, html) => {
  expect(opensMenu(html)).toBe(false);
});

it.each([
  ["a text field", "<input data-here>"],
  ["a password", '<input type="password" data-here>'],
])("%s keeps its menu with cut, copy and paste", (_, html) => {
  expect(opensMenu(html)).toBe(true);
});
