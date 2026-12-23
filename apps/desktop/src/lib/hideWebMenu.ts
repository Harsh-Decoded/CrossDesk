const TEXT_FIELD = 'input:not([type="checkbox"])';

/**
 * A right click opens no menu, because that of the web view is made for web pages: reload, save,
 * print. In a text field it has cut, copy and paste, so it stays there.
 */
export function hideWebMenu() {
  document.addEventListener("contextmenu", (event) => {
    const isTextField = event.target instanceof Element && event.target.matches(TEXT_FIELD);
    if (!isTextField) event.preventDefault();
  });
}
