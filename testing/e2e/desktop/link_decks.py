"""Writes the show-link decks the link scenarios open (links.mjs): the frame deck exported to a
PPTX, then one copy per link, its third slide covered by a clear rectangle whose click runs the
link. The presentations two of the links name are links.mjs's to write. A slide jump goes to the
fifth slide; the custom show 「지역별 상세」 holds the fifth slide. The decks of HOVERS hold a link
the pointer follows over the right half of a slide (hover-links.mjs).

Usage: python3 -I link_decks.py <deck.pptx> <out-dir>. Prints the decks written, one name per
line.
"""

import os
import sys
import zipfile

HLINK = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink"
SLIDE = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide"

# Each deck: its name, the click's action, and the relationship's target (kind, target), if any.
LINKS = [
    ("program", "ppaction://program", (HLINK, "계산기.app")),
    ("macro", "ppaction://macro?name=Module1.ShowTotals", None),
    ("verb", "ppaction://ole?verb=0", None),
    ("file", "ppaction://hlinkfile", (HLINK, "분기 실적.xlsx")),
    # A template is no presentation the show plays: it is asked about as a file another app opens.
    ("presentation", "ppaction://hlinkpres?slideindex=2&amp;slidetitle=", (HLINK, "연간 계획.potx")),
    # A presentation the show plays as a show of its own, and one that cannot be read
    # (links.mjs writes both beside the decks).
    ("linked", "ppaction://hlinkfile", (HLINK, "연간 계획.pptx")),
    ("linked-unreadable", "ppaction://hlinkfile", (HLINK, "손상됨/연간 계획.pptx")),
    # Linked shows two deep, each started on its third slide where its link stands, and the
    # link the deepest one holds (links.mjs names the copies).
    ("linked-deep", "ppaction://hlinkfile", (HLINK, "깊이 1.pptx#-1,3,")),
    ("deep-1", "ppaction://hlinkfile", (HLINK, "깊이 2.pptx#-1,3,")),
    ("deep-2", "ppaction://hlinkfile", (HLINK, "깊이 3.pptx#-1,3,")),
    ("kind", "ppaction://hlinkfile", (HLINK, "집계.xlsm")),
    ("remote", "ppaction://hlinkfile", (HLINK, "//서버/공유/분기 실적.xlsx")),
    ("jump", "ppaction://hlinksldjump", (SLIDE, "slide5.xml")),
    ("custom", "ppaction://customshow?id=0&amp;return=true", None),
]

# Links of the pointer (`a:hlinkHover`) over the right half of the slides named: each slide's
# action and the relationship's target, if any. The third and the fifth lead to each other.
HOVERS = {
    "hover-jumps": {
        3: ("ppaction://hlinksldjump", (SLIDE, "slide5.xml")),
        5: ("ppaction://hlinksldjump", (SLIDE, "slide3.xml")),
    },
    "hover-file": {3: ("ppaction://hlinkfile", (HLINK, "분기 실적.xlsx"))},
    "hover-program": {3: ("ppaction://program", (HLINK, "계산기.app"))},
}

COVER = (
    '<p:sp><p:nvSpPr><p:cNvPr id="900" name="link">'
    '<a:hlinkClick xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'r:id="{rid}" action="{action}"/></p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
    '<a:xfrm><a:off x="0" y="0"/><a:ext cx="12192000" cy="6858000"/></a:xfrm>'
    '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF">'
    '<a:alpha val="1000"/></a:srgbClr></a:solidFill></p:spPr></p:sp></p:spTree>'
)

HOVER_COVER = COVER.replace("a:hlinkClick", "a:hlinkHover").replace(
    '<a:off x="0" y="0"/><a:ext cx="12192000" cy="6858000"/>',
    '<a:off x="6096000" y="0"/><a:ext cx="6096000" cy="6858000"/>',
)


def slide_ids(presentation):
    """The relationship ids of the presentation's slides, in order."""
    out = []
    at = presentation.find("<p:sldIdLst>")
    end = presentation.find("</p:sldIdLst>", at)
    for part in presentation[at:end].split("<p:sldId ")[1:]:
        rid = part.split('r:id="', 1)[1].split('"', 1)[0]
        out.append(rid)
    return out


def write(source, out, name, action, target):
    path = os.path.join(out, f"{name}.pptx")
    with zipfile.ZipFile(source) as zin, zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as zout:
        presentation = zin.read("ppt/presentation.xml").decode()
        for item in zin.infolist():
            data = zin.read(item.filename)
            if item.filename == "ppt/slides/slide3.xml":
                rid = "rIdLink" if target else ""
                text = data.decode()
                if "</p:spTree>" not in text:
                    raise SystemExit("slide 3 has no shape tree")
                data = text.replace("</p:spTree>", COVER.format(rid=rid, action=action), 1).encode()
            elif item.filename == "ppt/slides/_rels/slide3.xml.rels" and target:
                kind, where = target
                mode = ' TargetMode="External"' if kind == HLINK else ""
                text = data.decode()
                data = text.replace(
                    "</Relationships>",
                    f'<Relationship Id="rIdLink" Type="{kind}" Target="{where}"{mode}/></Relationships>',
                ).encode()
            elif item.filename == "ppt/presentation.xml" and name == "custom":
                fifth = slide_ids(presentation)[4]
                shows = (
                    '<p:custShowLst><p:custShow name="지역별 상세" id="0"><p:sldLst>'
                    f'<p:sld r:id="{fifth}"/></p:sldLst></p:custShow></p:custShowLst>'
                )
                text = data.decode()
                at = text.index("<p:notesSz")
                end = text.index("/>", at) + 2
                data = (text[:end] + shows + text[end:]).encode()
            zout.writestr(item, data)
    print(name)


def write_hover(source, out, name, slides):
    """The deck with a link of the pointer over the right half of each slide of `slides`."""
    path = os.path.join(out, f"{name}.pptx")
    with zipfile.ZipFile(source) as zin, zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            for number, (action, (kind, where)) in slides.items():
                if item.filename == f"ppt/slides/slide{number}.xml":
                    text = data.decode()
                    if "</p:spTree>" not in text:
                        raise SystemExit(f"slide {number} has no shape tree")
                    cover = HOVER_COVER.format(rid="rIdLink", action=action)
                    data = text.replace("</p:spTree>", cover, 1).encode()
                elif item.filename == f"ppt/slides/_rels/slide{number}.xml.rels":
                    mode = ' TargetMode="External"' if kind == HLINK else ""
                    relationship = f'<Relationship Id="rIdLink" Type="{kind}" Target="{where}"{mode}/>'
                    data = data.decode().replace("</Relationships>", f"{relationship}</Relationships>").encode()
            zout.writestr(item, data)
    print(name)


def main():
    source, out = sys.argv[1], sys.argv[2]
    os.makedirs(out, exist_ok=True)
    for name, action, target in LINKS:
        write(source, out, name, action, target)
    for name, slides in HOVERS.items():
        write_hover(source, out, name, slides)


if __name__ == "__main__":
    main()
