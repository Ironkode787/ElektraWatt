#!/usr/bin/env python3
"""Makes the README's pictures from the sample project with the program itself (standard library only).

  python3 -I docs/images/src/pictures.py [--bin <dir>] [name ...]

`--bin` is the folder of the built `ew` and `elektrawatt` (default `target/debug`); without a name every picture is
made. A page picture is `ew render` of a page of a copy of `fixtures/sample/sample.ew`, cut to the part it shows; a
window picture is the frame its script in this folder paints (`elektrawatt --headless --visual`, 1920 x 1080 points),
without the title strip of the offscreen renderer and, where it says so, cut to the part it shows.

The README shows a picture across the page or as a tile, two to a row in a table, whose columns GitHub sizes by the
pictures' own widths: so every tile is TILE pixels wide, a page rendered at the dpi that gives it that width and a
window's part, TILE / 2 points wide, painted at 2 pixels per point. A picture across the page is the whole window or
a part of it at 1 pixel per point.
"""

import argparse
import math
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = HERE.parent
SAMPLE = ROOT / "fixtures" / "sample" / "sample.ew"
WINDOW = (1920, 1080)
STRIP_POINTS = 28
TILE = 1440

# Every picture: a page (`folio` and the part shown, x, y, width and height in mm from the sheet's top-left corner)
# or a window (its script is `<name>.ewui` here; the part shown, x, y, width and height in points, and its pixels per
# point, or None for the whole window).
PAGES = {
    "page-schematic": ("102", (10, 27, 140, 94.2)),
    "page-door": ("904", (84, 16, 100, 71.3)),
    "page-hole-table": ("925", (15, 14, 165, 117.5)),
    "page-wire-list": ("907.1", (15, 14, 162, 117.3)),
}
WINDOWS = {
    "window-schematic": None,
    "window-schematic-dark": None,
    "window-drive-cylinder": (598, 94, 1278, 856, 1),
    "window-route": (598, 94, 1278, 856, 1),
    "window-parts": (370, 94, 1542, 912, 1),
    "window-plc-station": (612, 132, TILE // 2, 486, 2),
    "window-package": (342, 152, TILE // 2, 522, 2),
}


def run(args, cwd):
    done = subprocess.run([str(a) for a in args], cwd=cwd, capture_output=True, text=True)
    if done.returncode != 0:
        sys.exit(f"{' '.join(map(str, args))} failed ({done.returncode}):\n{done.stdout[-2000:]}{done.stderr[-2000:]}")


def read_png(path, rows_needed):
    """The first `rows_needed` rows of an 8-bit, non-interlaced grey, RGB or RGBA PNG, unfiltered."""
    data = path.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        sys.exit(f"{path} is not a PNG")
    pos, idat, head = 8, [], None
    while pos < len(data):
        (n,) = struct.unpack(">I", data[pos:pos + 4])
        kind, body = data[pos + 4:pos + 8], data[pos + 8:pos + 8 + n]
        pos += 12 + n
        if kind == b"IHDR":
            head = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat.append(body)
    w, h, depth, ctype, _, _, interlace = head
    if depth != 8 or interlace or ctype not in (0, 2, 6):
        sys.exit(f"{path}: not an 8-bit grey, RGB or RGBA PNG without interlacing")
    bpp = {0: 1, 2: 3, 6: 4}[ctype]
    raw, stride = zlib.decompress(b"".join(idat)), w * bpp
    rows, prev = [], bytearray(stride)
    for y in range(min(h, rows_needed)):
        i = y * (stride + 1)
        ft, line = raw[i], bytearray(raw[i + 1:i + 1 + stride])
        if ft == 1:
            for x in range(bpp, stride):
                line[x] = (line[x] + line[x - bpp]) & 255
        elif ft == 2:
            line = bytearray(map(lambda a, b: (a + b) & 255, line, prev))
        elif ft == 3:
            for x in range(stride):
                line[x] = (line[x] + (((line[x - bpp] if x >= bpp else 0) + prev[x]) >> 1)) & 255
        elif ft == 4:
            for x in range(stride):
                a, b = (line[x - bpp], prev[x - bpp]) if x >= bpp else (0, 0)
                up = prev[x]
                p = a + up - b
                pa, pb, pc = abs(p - a), abs(p - up), abs(p - b)
                line[x] = (line[x] + (a if pa <= pb and pa <= pc else up if pb <= pc else b)) & 255
        rows.append(line)
        prev = line
    return w, h, bpp, rows


def write_cut(src, dst, box):
    """Writes the part `box` (x, y, width, height in pixels) of the PNG `src` to `dst`, as RGB when it is opaque."""
    x, y, cw, ch = box
    w, h, bpp, rows = read_png(src, y + ch)
    if x + cw > w or y + ch > h:
        sys.exit(f"{dst.name}: the part {box} is outside the {w} x {h} picture")
    cut = [r[x * bpp:(x + cw) * bpp] for r in rows[y:y + ch]]
    if bpp == 4 and all(r[3::4] == b"\xff" * cw for r in cut):
        for r in cut:
            del r[3::4]
        bpp = 3
    body, prev = bytearray(), bytes(cw * bpp)
    for line in cut:
        body.append(2)  # the Up filter: a window's and a page's rows repeat the row above
        body += bytes(map(lambda a, b: (a - b) & 255, line, prev))
        prev = line

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    ihdr = struct.pack(">IIBBBBB", cw, ch, 8, {1: 0, 3: 2, 4: 6}[bpp], 0, 0, 0)
    tmp = dst.with_suffix(".tmp")
    tmp.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(body), 9))
                    + chunk(b"IEND", b""))
    os.replace(tmp, dst)
    print(f"{dst.relative_to(ROOT)}: {cw} x {ch}, {dst.stat().st_size // 1024} kB")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--bin", type=Path, default=ROOT / "target" / "debug")
    parser.add_argument("names", nargs="*", metavar="name", help=", ".join([*PAGES, *WINDOWS]))
    args = parser.parse_args()
    unknown = [n for n in args.names if n not in PAGES and n not in WINDOWS]
    if unknown:
        parser.error(f"no picture is called {', '.join(unknown)}")
    exe = ".exe" if os.name == "nt" else ""
    ew, app = args.bin.resolve() / f"ew{exe}", args.bin.resolve() / f"elektrawatt{exe}"
    names = args.names or [*PAGES, *WINDOWS]
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        for name in names:
            work = tmp / name
            shutil.copytree(SAMPLE, work / "sample.ew")
            if name in PAGES:
                folio, (x, y, w, h) = PAGES[name]
                dpi = math.ceil(TILE * 25.4 / w)
                run([ew, "render", "sample.ew", "--page", folio, "--png", "--dpi", dpi, "--out", "page.png"], work)
                px = [round(x / 25.4 * dpi), round(y / 25.4 * dpi), TILE, round(h / 25.4 * dpi)]
                write_cut(work / "page.png", OUT / f"{name}.png", px)
            else:
                x, y, w, h, ppp = WINDOWS[name] or (0, 0, *WINDOW, 1)
                run([app, "--headless", "--script", HERE / f"{name}.ewui", "--config-dir", work / "config", "--visual",
                     "--frames", work / "frames", "--window", f"{WINDOW[0]}x{WINDOW[1]}", "--ppp", ppp], work)
                px = [x * ppp, y * ppp + STRIP_POINTS * ppp, w * ppp, h * ppp]
                write_cut(work / "frames" / f"{name}.png", OUT / f"{name}.png", px)


if __name__ == "__main__":
    main()
