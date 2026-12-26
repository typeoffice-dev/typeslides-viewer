#!/usr/bin/env python3
"""Copies a presentation as its first slide alone, without that slide's automatic advance, so
the slide stays for as long as a scenario reads it and the faces of the later slides are not
asked for: `unadvanced.py <in.pptx> <out.pptx>`."""

import re
import sys
import zipfile

SLIDE = "ppt/slides/slide1.xml"
PRESENTATION = "ppt/presentation.xml"


def main(source: str, target: str) -> None:
    with zipfile.ZipFile(source) as package, zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED) as out:
        for info in package.infolist():
            data = package.read(info)
            if info.filename == SLIDE:
                data = re.sub(rb'<p:transition [^>]*advTm="\d+"[^>]*/>', b"", data)
            elif info.filename == PRESENTATION:
                first = re.search(rb"<p:sldId [^>]*/>", data).group(0)
                data = re.sub(rb"(<p:sldIdLst>).*?(</p:sldIdLst>)", lambda m: m.group(1) + first + m.group(2), data, flags=re.S)
            out.writestr(info, data)


if __name__ == "__main__":
    main(*sys.argv[1:])
