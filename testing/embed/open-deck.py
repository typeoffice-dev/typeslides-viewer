#!/usr/bin/env python3
"""Makes a synthetic deck folder for the open-time runs (open.mjs).

    open-deck.py <out folder> <slides> --base <deck folder> [--media-mb N] [--picture-px W H]

Every slide holds a full-bleed JPEG photo of its own (smooth waves plus noise, so it does not
compress away), a title, a text box and, on every slide, a click animation. Odd slides open with
a morph transition and share two shapes with the slide before them (`morph="a"`, `morph="b"`).
With `--media-mb` every third slide also holds a video and an audio clip: the base deck's small
clip with random bytes after it, `N` MB in all, so the package carries media a build never decodes.
`--base` is a deck folder holding theme.ts, masters/ and media/clip.mp4, tone.mp3 and img/logo.png
(the builder's testing/decks/quarterly). JPEG files are made with macOS `sips`. Export the folder
with `typeslides export <folder> <out.pptx>`.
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


def slide_source(k, media):
    morph = k % 2 == 1
    transition = ' transition={{ morph: { option: "byObject" } }}' if morph else ""
    shift = 6 if morph else 2
    clip = ""
    if media and k % 3 == 0:
        clip = (
            f'      <Picture key="clip" src="img/logo.png" video="media/clip{k}.mp4" descr="Clip {k}"\n'
            '               frame={{ x: "20cm", y: "10cm", width: "8cm", height: "4.5cm" }} />\n'
            f'      <Picture key="tone" src="img/logo.png" audio={{{{ src: "media/tone{k}.mp3", duration: 1.044 }}}} descr="Tone {k}"\n'
            '               frame={{ x: "29cm", y: "10cm", width: "1.5cm", height: "1.5cm" }} />\n'
        )
    return (
        'import { Animate, Fade, Picture, Shape, Slide, TextBox, Title } from "@slideglance/components";\n\n'
        f"export default function S{k}() {{\n  return (\n"
        f'    <Slide layout="title-content" key="s{k}"{transition}>\n'
        f'      <Picture key="photo" src="img/p{k}.jpg" geometry="rect" frame={{{{ x: "0cm", y: "0cm", width: "33.867cm", height: "19.05cm" }}}} />\n'
        f"      <Title>Open slide {k}</Title>\n"
        f'      <Shape key="a" morph="a" geometry="rect" fill={{{{ scheme: "accent1" }}}} line="none"\n'
        f'             frame={{{{ x: "{shift}cm", y: "4cm", width: "5cm", height: "3cm" }}}} />\n'
        f'      <Shape key="b" morph="b" geometry="ellipse" fill={{{{ scheme: "accent2" }}}} line="none"\n'
        f'             frame={{{{ x: "{shift + 8}cm", y: "8cm", width: "4cm", height: "4cm" }}}} />\n'
        f'      <TextBox key="line" frame={{{{ x: "2cm", y: "14cm", width: "18cm", height: "2cm" }}}}>Line of slide {k}</TextBox>\n'
        f"{clip}"
        '      <Animate>\n        <Fade target="line" />\n      </Animate>\n'
        "    </Slide>\n  );\n}\n"
    )


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("slides", type=int)
    ap.add_argument("--base", required=True)
    ap.add_argument("--media-mb", type=float, default=0)
    ap.add_argument("--picture-px", type=int, nargs=2, default=[2400, 1350])
    a = ap.parse_args()
    if os.path.exists(a.out):
        shutil.rmtree(a.out)
    for sub in ("slides", "img", "media"):
        os.makedirs(os.path.join(a.out, sub))
    for item in ("theme.ts", "masters", "tsconfig.json", ".slideglance"):
        src = os.path.join(a.base, item)
        if os.path.exists(src):
            (shutil.copytree if os.path.isdir(src) else shutil.copy)(src, os.path.join(a.out, item))
    shutil.copy(os.path.join(a.base, "img", "logo.png"), os.path.join(a.out, "img", "logo.png"))
    clip = open(os.path.join(a.base, "media", "clip.mp4"), "rb").read()
    tone = open(os.path.join(a.base, "media", "tone.mp3"), "rb").read()
    media_slides = [k for k in range(a.slides) if k % 3 == 0]
    per_file = int(a.media_mb * 1_000_000 / max(1, 2 * len(media_slides))) if a.media_mb else 0
    rnd = random.Random(7)
    imports, uses = "", ""
    for k in range(a.slides):
        source = os.path.join(a.out, "img", f"source{k}.png")
        png(source, a.picture_px[0], a.picture_px[1], k + 1)
        subprocess.run(
            ["sips", "-s", "format", "jpeg", "-s", "formatOptions", "70", source, "--out",
             os.path.join(a.out, "img", f"p{k}.jpg")],
            check=True,
            capture_output=True,
        )
        os.remove(source)
        if per_file and k in media_slides:
            with open(os.path.join(a.out, "media", f"clip{k}.mp4"), "wb") as f:
                f.write(clip + rnd.randbytes(per_file))
            with open(os.path.join(a.out, "media", f"tone{k}.mp3"), "wb") as f:
                f.write(tone + rnd.randbytes(per_file))
        elif k in media_slides:
            shutil.copy(os.path.join(a.base, "media", "clip.mp4"), os.path.join(a.out, "media", f"clip{k}.mp4"))
            shutil.copy(os.path.join(a.base, "media", "tone.mp3"), os.path.join(a.out, "media", f"tone{k}.mp3"))
        imports += f'import S{k} from "./slides/s{k}";\n'
        uses += f"    <S{k} />\n"
        with open(os.path.join(a.out, "slides", f"s{k}.tsx"), "w") as f:
            f.write(slide_source(k, True))
    with open(os.path.join(a.out, "deck.tsx"), "w") as f:
        f.write(
            'import { Presentation } from "@slideglance/components";\n'
            'import { CorporateMaster } from "./masters/corporate";\n'
            f"{imports}\nexport default (\n"
            '  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>\n'
            f"    <CorporateMaster />\n{uses}  </Presentation>\n);\n"
        )


main()
