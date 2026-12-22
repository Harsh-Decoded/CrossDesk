"""Looks in the sources for things that break the rules of DESIGN.md.

python3 docs/design/check/rules.py
"""

import ast
import re
import sys
from pathlib import Path

SOURCES = Path(__file__).parent.parent / "src"
sys.path.append(str(SOURCES))
from parts import BRANDS, FONTS  # noqa: E402

FILES = ["parts.py", "desktop.py", "session.py", "phone.py"]

# What another device shows is another program: it keeps its own look in every brand.
OTHER_PROGRAMS = {
    "POINTER",
    "computer_picture",
    "computer_screen",
    "phone_picture",
    "phone_screen",
    "visitor_book",
}
NOT_A_SCREEN = {"BRANDS", "_company_choice", "board"}  # names of the example companies
AROUND_THE_PICTURE = "#26292b"

RULES = {
    "a fixed colour, use a role such as {{ c.ink }}": rf"(?!{AROUND_THE_PICTURE})#[0-9a-fA-F]{{3,8}}\b",
    "a line, use space, size or a soft fill": r"border(-(top|right|bottom|left))?: (?!0)",
    "a fixed font, use the font of the brand": r"font-family: (?!\{\{|\$)",
    "a text size that is not in the table": r"font-size: (?!(0|12px|14px|15px|16px|20px|24px|28px)\b|\$)",
    "a text weight other than 400 and 600": r"font-weight(: |=\")(?!400|600|\$)",
    "a fixed company name, use {{ b.company }}": r"CrossDesk",
    "capital letters as decoration": r"text-transform",
    "a hidden keyboard focus": r"outline: (none|0)",
    "a middle dot, arrow or long dash in the text": r"[·→—]",
}


def screen_code(path):
    """The code of a file by its top-level names, without docstrings and sample pictures."""
    text = path.read_text()
    for node in ast.parse(text).body:
        name = getattr(node, "name", None) or getattr(getattr(node, "targets", [None])[0], "id", "")
        if name in OTHER_PROGRAMS | NOT_A_SCREEN or isinstance(node, ast.Expr):
            continue
        code = ast.get_source_segment(text, node)
        note = ast.get_docstring(node, clean=False) if isinstance(node, ast.FunctionDef) else None
        yield node.lineno, code.replace(note, "") if note else code


def forgotten():
    """Companies and fonts that brand.js uses and parts.py does not list."""
    brands = (SOURCES / "brand.js").read_text()
    loaded = {font.split(":")[0].replace("+", " ") for font in FONTS}
    for company in re.findall(r'^  "?([^"\n]+?)"?: \{$', brands, re.MULTILINE):
        if company not in BRANDS:
            yield f"parts.py: BRANDS does not list {company}"
    for font in re.findall(r'font\("([^"]+)"', brands):
        if font not in loaded:
            yield f"parts.py: FONTS does not list {font}, so another font would be shown"


def main():
    problems = [*forgotten()] + [
        f"{name}:{line}: {rule}: {match[0]}"
        for name in FILES
        for line, code in screen_code(SOURCES / name)
        for rule, pattern in RULES.items()
        for match in re.finditer(pattern, code)
    ]
    print("\n".join(problems) or "rules: no problems")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
