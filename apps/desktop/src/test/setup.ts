import "@testing-library/jest-dom/vitest";

// jsdom knows the element <dialog>, but not how to open it. A browser gives the focus back to the
// element that had it before, if the dialog is still in the page when it closes.
const focusBefore = new WeakMap<HTMLDialogElement, HTMLElement>();
HTMLDialogElement.prototype.showModal = function showModal() {
  this.open = true;
  if (document.activeElement instanceof HTMLElement) focusBefore.set(this, document.activeElement);
};
HTMLDialogElement.prototype.close = function close() {
  this.open = false;
  if (this.isConnected) focusBefore.get(this)?.focus();
};

// jsdom has no pointer that could be captured.
HTMLElement.prototype.setPointerCapture = () => undefined;
