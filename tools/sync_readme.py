"""Regenerate the PROGRESS block in README.md from docs/MILESTONES.md.

Usage: python tools/sync_readme.py
Run after changing a slice state. The README is generated, do not edit the block.
"""

from pathlib import Path
import re

ROOT = Path(__file__).resolve().parent.parent
MILESTONES = ROOT / "docs" / "MILESTONES.md"
README = ROOT / "README.md"
BEGIN = "<!-- BEGIN PROGRESS -->"
END = "<!-- END PROGRESS -->"

STATES = {"✅": "done", "🚧": "in progress", "🔒": "blocked", "⬜": "open"}


def parse():
    rows = []
    section = ""
    for line in MILESTONES.read_text(encoding="utf-8").splitlines():
        if line.startswith("## "):
            section = line[3:].strip()
            continue
        if not line.startswith("| M") and not line.startswith("| C"):
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) < 4:
            continue
        ident, name, _accept, state = cells[:4]
        if not re.fullmatch(r"(?:M\d+\.\d+|C\d+)", ident):
            continue
        symbol = next((s for s in STATES if state.startswith(s)), "⬜")
        rows.append((section, ident, name, symbol))
    return rows


def render(rows):
    out = [
        BEGIN,
        "Generated from `docs/MILESTONES.md` by `tools/sync_readme.py`. Do not edit by hand.",
        "",
        "Status: ✅ done, 🚧 in progress, 🔒 blocked, ⬜ open.",
        "",
    ]
    section = ""
    for area, ident, name, symbol in rows:
        if area != section:
            section = area
            out += ["", f"### {section}", "", "| ID | Slice | State |", "|---|---|---|"]
        out.append(f"| {ident} | {name} | {symbol} |")
    counts = {s: sum(1 for r in rows if r[3] == s) for s in STATES}
    out += [
        "",
        f"{len(rows)} entries: "
        + ", ".join(f"{counts[s]} {STATES[s]}" for s in STATES),
        END,
    ]
    return "\n".join(out)


def main():
    text = README.read_text(encoding="utf-8")
    if BEGIN not in text or END not in text:
        raise SystemExit(f"README.md is missing {BEGIN} / {END}")
    start = text.index(BEGIN)
    stop = text.index(END) + len(END)
    README.write_text(text[:start] + render(parse()) + text[stop:], encoding="utf-8")
    print(f"synced {len(parse())} entries into README.md")


if __name__ == "__main__":
    main()
