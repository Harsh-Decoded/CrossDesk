#!/usr/bin/env python3
"""Reads the CrossDesk desktop app's window and presses its buttons, the way a person would,
through the accessibility bus. Used by scripts/desktop-host-scenarios.sh.

  crossdesk-ui.py wait-shown TEXT   waits until something on screen says TEXT
  crossdesk-ui.py wait-gone TEXT    waits until nothing on screen says TEXT
  crossdesk-ui.py press LABEL       presses the button LABEL

Needs python3-gi with the Atspi typelib (python3-pyatspi on Ubuntu).
"""
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, GLib  # noqa: E402

WAIT_SECONDS = 20
APP_NAMES = ("crossdesk-desktop", "CrossDesk")


def nodes():
    """Everything the CrossDesk app shows, depth first."""
    desktop = Atspi.get_desktop(0)
    stack = []
    for index in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(index)
        if app is not None and app.get_name() in APP_NAMES:
            stack.append(app)
    while stack:
        node = stack.pop()
        yield node
        stack.extend(node.get_child_at_index(i) for i in range(node.get_child_count()))


def says(node, text):
    if text in (node.get_name() or ""):
        return True
    content = node.get_text_iface()
    return content is not None and text in Atspi.Text.get_text(content, 0, -1)


def shown(text):
    return any(node is not None and says(node, text) for node in nodes())


def button(label):
    for node in nodes():
        if node is not None and node.get_role_name() in ("push button", "button") \
                and node.get_name() == label:
            return node
    return None


def look(question, text):
    """The answer of the screen, or None if a part of it went away in the meantime. That happens
    while the app starts."""
    try:
        return question(text)
    except GLib.Error:
        return None


def wait(text, wanted):
    deadline = time.time() + WAIT_SECONDS
    while time.time() < deadline:
        if look(shown, text) == wanted:
            return
        time.sleep(0.2)
    sys.exit(f"{text!r} is {'not ' if wanted else 'still '}on screen")


def press(label):
    deadline = time.time() + WAIT_SECONDS
    while time.time() < deadline:
        found = look(button, label)
        if found is not None:
            found.get_action_iface().do_action(0)
            return
        time.sleep(0.2)
    sys.exit(f"no {label!r} button on screen")


if __name__ == "__main__":
    command, argument = sys.argv[1], sys.argv[2]
    if command == "wait-shown":
        wait(argument, True)
    elif command == "wait-gone":
        wait(argument, False)
    elif command == "press":
        press(argument)
    else:
        sys.exit(f"unknown command {command!r}")
