#!/usr/bin/env python3
"""Looks at and answers the desktop's screen-sharing dialog, the way a person would, through
the accessibility bus. Used by the Wayland portal tests inside scripts/headless-gnome.sh.

  portal-dialog.py count          prints how many screen-sharing dialogs are open
  portal-dialog.py wait-count N   waits until exactly N screen-sharing dialogs are open
  portal-dialog.py press LABEL    presses the button LABEL (Share, Cancel) in an open dialog

Needs python3-gi with the Atspi typelib (python3-pyatspi on Ubuntu).
"""
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi  # noqa: E402

WAIT_SECONDS = 10


def portal_apps():
    """The accessible applications that draw portal dialogs (xdg-desktop-portal-gnome etc.)."""
    desktop = Atspi.get_desktop(0)
    for index in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(index)
        if app is not None and (app.get_name() or "").startswith("xdg-desktop-portal"):
            yield app


def dialogs():
    found = []
    for app in portal_apps():
        for index in range(app.get_child_count()):
            window = app.get_child_at_index(index)
            if window is not None:
                found.append(window)
    return found


def find_button(root, label):
    stack = [root]
    while stack:
        node = stack.pop()
        if node is None:
            continue
        if node.get_role_name() in ("push button", "button") and node.get_name() == label:
            return node
        stack.extend(node.get_child_at_index(i) for i in range(node.get_child_count()))
    return None


def wait_count(expected):
    deadline = time.time() + WAIT_SECONDS
    while time.time() < deadline:
        if len(dialogs()) == expected:
            return
        time.sleep(0.1)
    sys.exit(f"expected {expected} screen-sharing dialogs, found {len(dialogs())}")


def press(label):
    deadline = time.time() + WAIT_SECONDS
    while time.time() < deadline:
        for dialog in dialogs():
            button = find_button(dialog, label)
            if button is not None:
                button.get_action_iface().do_action(0)
                return
        time.sleep(0.1)
    sys.exit(f"no {label!r} button in a screen-sharing dialog")


if __name__ == "__main__":
    command, argument = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else ""
    if command == "count":
        print(len(dialogs()))
    elif command == "wait-count":
        wait_count(int(argument))
    elif command == "press":
        press(argument)
    else:
        sys.exit(f"unknown command {command!r}")
