"""Writes the deck the skipped-element scenarios show (skipped-element.mjs, desktop/skipped.mjs):
the frame deck exported to a PPTX whose first slide is replaced by three white boxes on a dark
ground, one click playing two effects at once: the middle box's middle is set to a share of
the slide whose length in px is past every number, which no frame can draw, and the right box fades
in. Only the middle box cannot be drawn, so a show that leaves out that element draws the other two.

Usage: python3 -I skipped_element_deck.py <deck.pptx> <out.pptx>
"""

import sys
import zipfile

NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"'
)
WIDTH, HEIGHT = 12192000, 6858000


def box(spid, name, left):
    x, y, w, h = round(WIDTH * left), round(HEIGHT * 0.3), round(WIDTH * 0.2), round(HEIGHT * 0.4)
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>'
        "<a:ln><a:noFill/></a:ln></p:spPr></p:sp>"
    )


def target(spid):
    return f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl>'


# The middle box set so far off that its place in px is no finite number, so no frame can draw it.
NO_PLACE = (
    '<p:par><p:cTn id="6" presetID="9" presetClass="emph" presetSubtype="0" fill="hold" nodeType="clickEffect">'
    '<p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr>'
    f'<p:cTn id="7" dur="1" fill="hold"/>{target(3)}<p:attrNameLst><p:attrName>ppt_x</p:attrName>'
    '</p:attrNameLst></p:cBhvr><p:to><p:strVal val="1e307"/></p:to></p:set></p:childTnLst></p:cTn></p:par>'
)
# The right box fades in with it.
FADE_IN = (
    '<p:par><p:cTn id="8" presetID="10" presetClass="entr" presetSubtype="0" fill="hold" nodeType="withEffect">'
    '<p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr>'
    f'<p:cTn id="9" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn>{target(4)}'
    '<p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr>'
    '<p:to><p:strVal val="visible"/></p:to></p:set><p:animEffect transition="in" filter="fade"><p:cBhvr>'
    f'<p:cTn id="10" dur="500"/>{target(4)}</p:cBhvr></p:animEffect></p:childTnLst></p:cTn></p:par>'
)
TIMING = (
    '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>'
    '<p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>'
    '<p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst>'
    '<p:par><p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
    f"{NO_PLACE}{FADE_IN}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"
    '</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl>'
    '</p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl>'
    "</p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"
)
SLIDE = (
    "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
    f"<p:sld {NS}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val=\"101010\"/></a:solidFill><a:effectLst/>"
    '</p:bgPr></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
    f"<p:grpSpPr/>{box(2, 'left', 0.08)}{box(3, 'middle', 0.38)}{box(4, 'right', 0.68)}</p:spTree></p:cSld>"
    f"<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{TIMING}</p:sld>"
)


def main(source, out):
    with zipfile.ZipFile(source) as zin, zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if item.filename == "ppt/slides/slide1.xml":
                data = SLIDE.encode()
            zout.writestr(item, data)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    main(sys.argv[1], sys.argv[2])
