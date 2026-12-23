#!/usr/bin/env python3
"""Looks at and answers the desktop's screen-sharing dialog, the way a person would, through
the accessibility bus. Used by the Wayland portal tests inside scripts/headless-gnome.sh.

  portal-dialog.py count          prints how many screen-sharing dialogs are open
  portal-dialog.py wait-count N   waits until exactly N screen-sharing dialogs are open
  portal-dialog.py press LABEL    presses the button LABEL (Cancel) in an open dialog
  portal-dialog.py share          chooses all screens in an open dialog and presses "Share"
  portal-dialog.py allow-input    turns on "Allow Remote Interaction" in an open dialog

Needs python3-gi with the Atspi typelib (python3-pyatspi on Ubuntu).
"""
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi  # noqa: E402

WAIT_SECONDS = 10
BUTTONS = ("push button", "button")
SWITCHES = ("switch", "toggle switch", "check box")
SCREENS = ("toggle button",)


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


def controls(root, roles):
    stack = [root]
    while stack:
        node = stack.pop()
        if node is None:
            continue
        if node.get_role_name() in roles:
            yield node
        stack.extend(node.get_child_at_index(i) for i in range(node.get_child_count()))


def find_control(root, roles, label):
    return next((node for node in controls(root, roles) if node.get_name() == label), None)


def is_in_state(control, state):
    return control.get_state_set().contains(state)


def wait_count(expected):
    deadline = time.time() + WAIT_SECONDS
    while time.time() < deadline:
        if len(dialogs()) == expected:
            return
        time.sleep(0.1)
    sys.exit(f"expected {expected} screen-sharing dialogs, found {len(dialogs())}")


def press(roles, label):
    deadline = time.time() + WAIT_SECONDS
    while time.time() < deadline:
        for dialog in dialogs():
            control = find_control(dialog, roles, label)
            if control is not None and is_in_state(control, Atspi.StateType.SENSITIVE):
                control.get_action_iface().do_action(0)
                return
        time.sleep(0.1)
    sys.exit(f"no {label!r} to press in a screen-sharing dialog")


def choose_all_screens():
    deadline = time.time() + WAIT_SECONDS
    while time.time() < deadline:
        screens = [screen for dialog in dialogs() for screen in controls(dialog, SCREENS)]
        for screen in screens:
            if not is_in_state(screen, Atspi.StateType.PRESSED):
                screen.get_action_iface().do_action(0)
        if screens:
            return
        time.sleep(0.1)
    sys.exit("no screens in a screen-sharing dialog")


if __name__ == "__main__":
    command, argument = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else ""
    if command == "count":
        print(len(dialogs()))
    elif command == "wait-count":
        wait_count(int(argument))
    elif command == "press":
        press(BUTTONS, argument)
    elif command == "share":
        choose_all_screens()
        press(BUTTONS, "Share")
    elif command == "allow-input":
        press(SWITCHES, "Allow Remote Interaction")
    else:
        sys.exit(f"unknown command {command!r}")
