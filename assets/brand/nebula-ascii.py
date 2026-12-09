#!/usr/bin/env python3
"""Nebula's logo as colored ASCII art, from nebula-mark.svg.

    python3 assets/brand/nebula-ascii.py [columns]

Writes beside itself:
- nebula-logo.ans    the logo in 24-bit color for a terminal (`cat assets/brand/nebula-logo.ans`)
- nebula-ascii.svg   the same as an image, for the README (GitHub shows no terminal colors)
- nebula-ascii.json  rows of [text, color] runs, for the app's About and the website

Needs rsvg-convert and ImageMagick (`magick`). Each cell samples the logo at a terminal cell's shape (about twice as
tall as wide); its character goes by how much of the cell the logo covers, its color is the logo's there.
"""

import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
COLS = int(sys.argv[1]) if len(sys.argv) > 1 else 48
# A terminal cell is about 2.1 times as tall as it is wide.
ROWS = round(COLS / 2.1)
# From a sliver of the logo to all of it.
RAMP = " .:-=+*#%@"


def pixels():
    svg = HERE / "nebula-mark.svg"
    png = subprocess.run(["rsvg-convert", "-w", "512", "-h", "512", str(svg)], check=True, capture_output=True).stdout
    raw = subprocess.run(
        ["magick", "png:-", "-resize", f"{COLS}x{ROWS}!", "-depth", "8", "rgba:-"],
        input=png,
        check=True,
        capture_output=True,
    ).stdout
    return [[tuple(raw[(y * COLS + x) * 4 : (y * COLS + x) * 4 + 4]) for x in range(COLS)] for y in range(ROWS)]


def cells():
    rows = []
    for line in pixels():
        row = []
        for r, g, b, a in line:
            cover = a / 255
            ch = RAMP[min(len(RAMP) - 1, round(cover * (len(RAMP) - 1)))]
            row.append((ch, f"#{r:02x}{g:02x}{b:02x}" if ch != " " else None))
        rows.append(row)
    # Drop empty rows and columns around the logo.
    rows = [r for r in rows if any(c for _, c in r)]
    used = [x for x in range(COLS) if any(r[x][1] for r in rows)]
    lo, hi = min(used), max(used) + 1
    return [r[lo:hi] for r in rows]


def runs(row):
    """A row as [text, color] runs: neighbors of one color merged; blanks carry color None."""
    out = []
    for ch, color in row:
        if out and out[-1][1] == color:
            out[-1][0] += ch
        else:
            out.append([ch, color])
    while out and out[-1][1] is None:
        out.pop()
    return out


def main():
    grid = cells()
    rows = [runs(r) for r in grid]
    (HERE / "nebula-ascii.json").write_text(json.dumps(rows, ensure_ascii=False) + "\n")

    ans = []
    for row in rows:
        line = ""
        for text, color in row:
            if color is None:
                line += text
            else:
                r, g, b = (int(color[i : i + 2], 16) for i in (1, 3, 5))
                line += f"\x1b[38;2;{r};{g};{b}m{text}"
        ans.append(line + "\x1b[0m")
    (HERE / "nebula-logo.ans").write_text("\n".join(ans) + "\n")

    # The SVG: one text line per row, a tspan per run, on the app's deep-space color.
    cw, lh, pad = 9.6, 18, 20
    width = max(sum(len(t) for t, _ in r) for r in rows) * cw + 2 * pad
    height = len(rows) * lh + 2 * pad
    lines = []
    for y, row in enumerate(rows):
        spans = "".join(
            f'<tspan fill="{c}">{t}</tspan>' if c else f"<tspan>{t}</tspan>" for t, c in row
        )
        lines.append(f'<text x="{pad}" y="{pad + (y + 0.8) * lh:.1f}" xml:space="preserve">{spans}</text>')
    svg = (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.0f} {height:.0f}" width="{width:.0f}" '
        f'height="{height:.0f}" font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace" '
        f'font-size="16" font-weight="700">\n<title>Nebula</title>\n'
        f'<rect width="100%" height="100%" rx="16" fill="#0c0a1f"/>\n' + "\n".join(lines) + "\n</svg>\n"
    )
    (HERE / "nebula-ascii.svg").write_text(svg)
    print("\n".join(ans))


if __name__ == "__main__":
    main()
