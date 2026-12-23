import "@testing-library/jest-dom/vitest";

// jsdom knows the element <dialog>, but not how to open it.
HTMLDialogElement.prototype.showModal = function showModal() {
  this.open = true;
};
HTMLDialogElement.prototype.close = function close() {
  this.open = false;
};
