"""Writes the deck the failed-slide scenario (failed-slide.mjs) shows: the frame deck exported to
a PPTX, its first slide given a fill of a preset colour no table holds (the package reads, the
renderer refuses the slide) and its second slide emptied onto a dark background and entered by a
fade of three seconds, so a frame of the change that stands on a white card is told from the
slide's dark one by its pixels.

Usage: python3 -I failed_slide_deck.py <deck.pptx> <out.pptx>
"""

import re
import sys
import zipfile

UNKNOWN_COLOUR = '<a:solidFill><a:prstClr val="noSuchColour"/></a:solidFill>'
DARK = '<p:bg><p:bgPr><a:solidFill><a:srgbClr val="101010"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>'
FADE = (
    '<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">'
    '<mc:Choice xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" Requires="p14">'
    '<p:transition spd="slow" p14:dur="3000"><p:fade/></p:transition></mc:Choice>'
    '<mc:Fallback><p:transition spd="slow"><p:fade/></p:transition></mc:Fallback>'
    "</mc:AlternateContent>"
)


def break_first_slide(xml):
    """`xml` with a fill the renderer refuses on the first shape's properties."""
    at = xml.find("<p:spPr>")
    if at >= 0:
        at += len("<p:spPr>")
        return xml[:at] + UNKNOWN_COLOUR + xml[at:]
    if "<p:spPr/>" not in xml:
        raise SystemExit("slide 1 has no shape with properties")
    return xml.replace("<p:spPr/>", f"<p:spPr>{UNKNOWN_COLOUR}</p:spPr>", 1)


def dark_fade_slide(xml):
    """`xml` emptied of shapes, on a dark background, entered by a fade of three seconds."""
    xml = re.sub(r"<p:bg>.*?</p:bg>", "", xml, flags=re.S)
    xml = re.sub(r"(<p:cSld\b[^>]*>)", lambda m: m.group(1) + DARK, xml, count=1)
    tree_end = xml.find("</p:spTree>")
    group = xml.find("</p:grpSpPr>")
    if tree_end < 0 or group < 0:
        raise SystemExit("slide 2 has no shape tree")
    xml = xml[: group + len("</p:grpSpPr>")] + xml[tree_end:]
    xml = re.sub(r"<mc:AlternateContent\b.*?</mc:AlternateContent>", "", xml, flags=re.S)
    xml = re.sub(r"<p:transition\b[^>]*?/>|<p:transition\b.*?</p:transition>", "", xml, flags=re.S)
    # The slide's change stands after its content and its colour map override.
    at = xml.find("</p:cSld>") + len("</p:cSld>")
    override = re.match(r"<p:clrMapOvr>.*?</p:clrMapOvr>|<p:clrMapOvr/>", xml[at:], flags=re.S)
    if override:
        at += override.end()
    return xml[:at] + FADE + xml[at:]


def main(source, out):
    with zipfile.ZipFile(source) as zin, zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if item.filename == "ppt/slides/slide1.xml":
                data = break_first_slide(data.decode()).encode()
            elif item.filename == "ppt/slides/slide2.xml":
                data = dark_fade_slide(data.decode()).encode()
            zout.writestr(item, data)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    main(sys.argv[1], sys.argv[2])
