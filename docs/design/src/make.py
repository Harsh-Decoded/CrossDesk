"""Builds every screen and the index of the canvas into docs/design/build/ (ignored by git).

python3 docs/design/src/make.py
"""

import json
import re
import shutil
from html import unescape
from pathlib import Path

import brand_page
import desktop
import phone
import session
import tray
from boards import BOARDS, PAGES
from parts import WIDEST_PICTURE

BUILD = Path(__file__).parent.parent / "build"

# Distances on the canvas: between boards, between rows, and from a row to its title. The title is
# high enough to leave the name and the play button of the first board free, also when zoomed out.
GAP, ROW_GAP, TITLE_ABOVE = 80, 600, 460


def screens():
    apps = [module.build() for module in (desktop, session, phone, tray, brand_page)]
    return {name: html for app in apps for name, html in app.items()} | BOARDS


def size_and_title(html):
    size = re.search(r'"\$preview": \{"width": (\d+), "height": (\d+)', html)
    title = re.search(r"<title>(.*?)</title>", html)
    return int(size[1]), int(size[2]), unescape(title[1])


def canvas_index(files):
    """Places every board: pages, and in each page rows with a title."""
    boards, titles = {}, {}
    for page, _, rows in PAGES:
        y = 0
        for title, names in rows.items():
            names = names.split()
            x = tallest = 0
            for name in names:
                width, height, text = size_and_title(files[name])
                boards[name + ".dc.html"] = {
                    "x": x,
                    "y": y,
                    "w": width,
                    "h": height,
                    "title": text,
                    "page": page,
                    "is_interactive": True,
                    **({"expand": "fill"} if width > WIDEST_PICTURE else {}),
                }
                x += width + GAP
                tallest = max(tallest, height)
            if title:
                titles["t-" + names[0].lower()] = {
                    "x": 0,
                    "y": y - TITLE_ABOVE,
                    "text": title,
                    "kind": "title1",
                    "maxW": max(x - GAP, 2000),
                    "page": page,
                }
            y += tallest + ROW_GAP

    unplaced = {name + ".dc.html" for name in files} ^ set(boards)
    assert not unplaced, f"BOARDS and PAGES disagree about {unplaced}"
    return {
        "v": 3,
        "attachments": {},
        "boards": boards,
        "createdOnFiles": {"at": "2026-12-22T10:00:00Z", "v": 1},
        "designSystems": [],
        "launch": {"view": "canvas"},
        "notes": titles,
        "order": list(boards),
        "pages": [{"id": page, "name": name} for page, name, _ in PAGES],
        "title": "CrossDesk new design preview",
    }


if __name__ == "__main__":
    files = screens()
    shutil.rmtree(BUILD, ignore_errors=True)
    BUILD.mkdir()
    for name, html in files.items():
        (BUILD / f"{name}.dc.html").write_text(html)
    index = json.dumps(canvas_index(files), indent=1, ensure_ascii=False)
    (BUILD / "canvas.json").write_text(index)
    print(f"{len(files)} screens in {BUILD}")
