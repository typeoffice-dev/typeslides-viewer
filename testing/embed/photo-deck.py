#!/usr/bin/env python3
"""Makes a synthetic photo-heavy deck folder for the grid cost run (grid-cost.mjs).

    photo-deck.py <out folder> <slides> <distinct pictures> [<width> <height>]

Each slide is one full-bleed JPEG photo (a picture with no geometry is drawn as nothing, so the
picture says `geometry="rect"`) (smooth colour waves plus noise, so it does not compress
away) and a title. Slide k shows picture k mod <distinct>; a copy of a picture carries its index
after the JPEG's end marker, which decoders ignore and which makes its bytes, and so its decode
cache key, its own. The deck folder needs a deck's theme and master: pass `--base <folder>` (a
deck folder holding theme.ts, masters/ and fonts/, such as typeslides-canvas/tests/deck). JPEG
files are made with macOS `sips`. Export the folder with `typeslides export <folder> <out.pptx>`.
"""
import argparse
import math
import os
import random
import shutil
import struct
import subprocess
import zlib


def png(path, width, height, seed):
    rnd = random.Random(seed)
    fx, fy = rnd.uniform(1, 4), rnd.uniform(1, 4)
    rows = []
    for y in range(height):
        row = bytearray([0])
        for x in range(width):
            base = 128 + 100 * math.sin(fx * x / width * 6.28 + seed) * math.cos(fy * y / height * 6.28)
            noise = rnd.randint(-28, 28)
            row += bytes(
                (
                    max(0, min(255, int(base + noise))),
                    max(0, min(255, int(base * 0.8 + 40 + noise))),
                    max(0, min(255, int(255 - base * 0.7 + noise))),
                )
            )
        rows.append(bytes(row))

    def chunk(kind, data):
        body = struct.pack(">I", len(data)) + kind + data
        return body + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

    with open(path, "wb") as out:
        out.write(
            b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(b"".join(rows), 1))
            + chunk(b"IEND", b"")
        )


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("slides", type=int)
    ap.add_argument("distinct", type=int)
    ap.add_argument("width", type=int, nargs="?", default=2400)
    ap.add_argument("height", type=int, nargs="?", default=1600)
    ap.add_argument("--base", required=True)
    a = ap.parse_args()
    if os.path.exists(a.out):
        shutil.rmtree(a.out)
    os.makedirs(os.path.join(a.out, "slides"))
    os.makedirs(os.path.join(a.out, "img"))
    for item in ("theme.ts", "masters", "fonts"):
        src = os.path.join(a.base, item)
        (shutil.copytree if os.path.isdir(src) else shutil.copy)(src, os.path.join(a.out, item))
    pictures = []
    for i in range(min(a.distinct, a.slides)):
        source = os.path.join(a.out, "img", f"source{i}.png")
        png(source, a.width, a.height, i + 1)
        target = os.path.join(a.out, "img", f"source{i}.jpg")
        subprocess.run(
            ["sips", "-s", "format", "jpeg", "-s", "formatOptions", "70", source, "--out", target],
            check=True,
            capture_output=True,
        )
        os.remove(source)
        with open(target, "rb") as f:
            pictures.append(f.read())
        os.remove(target)
    imports, uses = "", ""
    for k in range(a.slides):
        with open(os.path.join(a.out, "img", f"p{k}.jpg"), "wb") as f:
            f.write(pictures[k % len(pictures)] + k.to_bytes(4, "big"))
        imports += f'import S{k} from "./slides/s{k}";\n'
        uses += f"    <S{k} />\n"
        with open(os.path.join(a.out, "slides", f"s{k}.tsx"), "w") as f:
            f.write(
                'import { Picture, Slide, Title } from "@slideglance/components";\n\n'
                f"export default function S{k}() {{\n  return (\n"
                f'    <Slide layout="title-content" key="s{k}">\n'
                f'      <Picture key="photo" src="img/p{k}.jpg" geometry="rect" frame={{{{ x: "0cm", y: "0cm", width: "33.867cm", height: "19.05cm" }}}} />\n'
                f"      <Title>Photo slide {k}</Title>\n    </Slide>\n  );\n}}\n"
            )
    with open(os.path.join(a.out, "deck.tsx"), "w") as f:
        f.write(
            'import { Presentation } from "@slideglance/components";\n'
            'import { CorporateMaster } from "./masters/corporate";\n'
            f"{imports}\nexport default (\n"
            '  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>\n'
            f"    <CorporateMaster />\n{uses}  </Presentation>\n);\n"
        )


main()
