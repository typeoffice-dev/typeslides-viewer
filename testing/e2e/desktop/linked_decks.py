"""Writes the deck the linked-picture scenario opens (pictures.mjs): the example presentation
exported to a PPTX with three pictures added to its first slide, each linking its file through an
external relationship and embedding none, and the one file they can reach written beside it:

- at 2, 2 cm, 6 by 6 cm: `green.png`, beside the deck, a green picture;
- at 10, 2 cm, 6 by 6 cm: `missing.png`, which is not there;
- at 18, 2 cm, 6 by 6 cm: `//attacker.invalid/share/x.png`, a share the viewer never opens.

Usage: python3 -I linked_decks.py <deck.pptx> <out-dir>. Writes <out-dir>/linked.pptx and
<out-dir>/green.png.
"""

import os
import re
import struct
import sys
import zipfile
import zlib

IMAGE = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"
R_NS = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
EMU_PER_CM = 360000
TARGETS = [(2, "green.png"), (10, "missing.png"), (18, "//attacker.invalid/share/x.png")]


def png(w, h, rgb):
    raw = b"".join(b"\x00" + bytes(rgb) * w for _ in range(h))

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


def picture(n, x_cm):
    e = EMU_PER_CM
    return (f'<p:pic xmlns:r="{R_NS}"><p:nvPicPr><p:cNvPr id="{900 + n}" name="Linked {n}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
            f'<p:blipFill><a:blip r:link="rIdLinked{n}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
            f'<p:spPr><a:xfrm><a:off x="{x_cm * e}" y="{2 * e}"/><a:ext cx="{6 * e}" cy="{6 * e}"/></a:xfrm>'
            '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>')


def main():
    source, out = sys.argv[1], sys.argv[2]
    os.makedirs(out, exist_ok=True)
    zin = zipfile.ZipFile(source)
    names = zin.namelist()
    presentation_rels = zin.read("ppt/_rels/presentation.xml.rels").decode()
    presentation = zin.read("ppt/presentation.xml").decode()
    first_id = re.search(r'<p:sldId [^>]*r:id="([^"]+)"', presentation).group(1)
    target = re.search(rf'Id="{first_id}"[^>]*Target="([^"]+)"', presentation_rels)
    if target is None:
        target = re.search(rf'Target="([^"]+)"[^>]*Id="{first_id}"', presentation_rels)
    slide = "ppt/" + target.group(1).lstrip("/").removeprefix("ppt/")
    rels = slide.replace("slides/", "slides/_rels/") + ".rels"
    zout = zipfile.ZipFile(os.path.join(out, "linked.pptx"), "w", zipfile.ZIP_DEFLATED)
    for name in names:
        data = zin.read(name)
        if name == slide:
            text = data.decode()
            pictures = "".join(picture(n, x) for n, (x, _) in enumerate(TARGETS))
            text = text.replace("</p:spTree>", pictures + "</p:spTree>", 1)
            data = text.encode()
        elif name == rels:
            text = data.decode()
            added = "".join(
                f'<Relationship Id="rIdLinked{n}" Type="{IMAGE}" Target="{t}" TargetMode="External"/>'
                for n, (_, t) in enumerate(TARGETS))
            data = text.replace("</Relationships>", added + "</Relationships>", 1).encode()
        zout.writestr(zin.getinfo(name), data)
    zout.close()
    with open(os.path.join(out, "green.png"), "wb") as f:
        f.write(png(8, 8, (30, 180, 60)))


main()
