"""Writes the media decks the media scenarios open (media.mjs, web/scenarios.mjs): the example
presentation exported to a PPTX, then one copy per media feature on its media slide (4). The
example's video and sound pictures state no geometry, so PowerPoint draws them nowhere and nothing
on the slide can be pressed; every copy gives them a rectangle. The video is a second long, so every
copy but `once` repeats it until it is stopped (`repeatCount="indefinite"` on its media node), which
leaves a scenario time to act on it:

- plain: the media slide as the example has it, its video and sound drawn;
- once: the same, the video played once;
- captions: the video carries a WebVTT caption track (p173:tracksInfo) whose one cue covers its
  whole first minute;
- cameo: a cameo placeholder (p232:cameo) at the slide's lower right;
- highlight: a button whose click is highlighted (highlightClick) and plays a sound (a:snd);
- linked: the video's media is linked to a file that is not there (r:link);
- online: the video is linked to an address on the web that names no host (the reserved name
  `invalid`) and starts with the slide;
- bookmarks: the one-second video carries bookmarks at 250 and 750 ms (p14:bmkLst);
- gif: an animated GIF of red and green, half a second each, beside the video;
- transition: slide 5 comes in with a sound (p:sndAc) that repeats until the next sound event;
- effect-sound: slide 5 holds a box that appears with the slide and plays a sound as it does (an
  effect's sound: p:audio aimed at p:sndTgt in the effect's p:subTnLst, as PowerPoint writes it);
- first-sound: the same, that slide moved to the front, so its sound plays as the show begins.

The frame decks (frame-captions, frame-cameo, frame-highlight, frame-linked) give the media slide the
content of the mockup's media frames (editor docs/design/mockup/parts/75-viewer-media.js, a 2560 by
1440 point slide): the title 「분기 소개」, then the video, the cameo or the button at the frame's
rectangle, so the show's capture is held to the frame:

- frame-captions: the video at 1280 by 720 from (640, 360) with the caption track, its poster the
  frame's dark gradient;
- frame-cameo: three bullet lines and the cameo's ellipse at (1880, 880), 480 by 480;
- frame-highlight: the pill button 「자세히 보기」 at (1840, 1100), 520 by 140, highlighted on click;
- frame-linked: the video linked to a file that is not there.

Usage: python3 -I media_decks.py <deck.pptx> <out-dir>. Prints the decks written, one name per
line.
"""

import io
import math
import os
import re
import struct
import sys
import wave
import zlib
import zipfile

AUDIO = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio"
IMAGE = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"
MEDIA = "http://schemas.microsoft.com/office/2007/relationships/media"
TRACK = "http://schemas.microsoft.com/office/2017/04/relationships/track"
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
)

CUE = "WEBVTT\n\n00:00:00.000 --> 00:01:00.000\nQuarterly results in one minute\n"
FRAME_CUE = "WEBVTT\n\n00:00:00.000 --> 00:01:00.000\n올해 분기 매출은 전년보다 18% 늘었습니다.\n"

CAMEO = (
    '<p:pic><p:nvPicPr><p:cNvPr id="901" name="Camera"/><p:cNvPicPr/><p:nvPr><p:ph idx="90">'
    '<p:extLst><p:ext uri="{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}">'
    '<p232:phTypeExt xmlns:p232="http://schemas.microsoft.com/office/powerpoint/2023/02/main">'
    "<p232:type><p232:cameo/></p232:type></p232:phTypeExt></p:ext></p:extLst></p:ph></p:nvPr>"
    '</p:nvPicPr><p:blipFill/><p:spPr><a:xfrm><a:off x="9000000" y="4500000"/>'
    '<a:ext cx="2160000" cy="1620000"/></a:xfrm><a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom>'
    "</p:spPr></p:pic></p:spTree>"
)

BUTTON = (
    '<p:sp><p:nvSpPr><p:cNvPr id="902" name="Button"><a:hlinkClick r:id="" '
    'action="ppaction://noaction" highlightClick="1"><a:snd r:embed="rIdClick" name="click.wav"/>'
    '</a:hlinkClick></p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm>'
    '<a:off x="9000000" y="5040000"/><a:ext cx="2160000" cy="720000"/></a:xfrm>'
    '<a:prstGeom prst="roundRect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="2F6FBF"/>'
    "</a:solidFill></p:spPr></p:sp></p:spTree>"
)

GIF_PICTURE = (
    '<p:pic><p:nvPicPr><p:cNvPr id="903" name="Blink"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
    '<p:blipFill><a:blip r:embed="rIdBlink"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
    '<p:spPr><a:xfrm><a:off x="9000000" y="3600000"/><a:ext cx="1440000" cy="1440000"/></a:xfrm>'
    '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic></p:spTree>'
)

EFFECT_BOX = (
    '<p:sp><p:nvSpPr><p:cNvPr id="904" name="Sounding box"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
    '<a:xfrm><a:off x="9000000" y="5040000"/><a:ext cx="2160000" cy="720000"/></a:xfrm>'
    '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="2F6FBF"/></a:solidFill>'
    "</p:spPr></p:sp></p:spTree>"
)

# The box appears with the slide (an after-previous effect first in the main sequence) and plays
# effect.wav from the effect's start.
EFFECT_SOUND = (
    '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>'
    '<p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>'
    '<p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/><p:cond evt="onBegin" delay="0">'
    '<p:tn val="2"/></p:cond></p:stCondLst><p:childTnLst><p:par><p:cTn id="4" fill="hold"><p:stCondLst>'
    '<p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="5" presetID="1" presetClass="entr" '
    'presetSubtype="0" fill="hold" nodeType="afterEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst>'
    '<p:childTnLst><p:set><p:cBhvr><p:cTn id="6" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/>'
    '</p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="904"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility'
    '</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set></p:childTnLst>'
    '<p:subTnLst><p:audio><p:cMediaNode><p:cTn display="0" masterRel="sameClick"><p:stCondLst>'
    '<p:cond evt="begin" delay="0"><p:tn val="5"/></p:cond></p:stCondLst><p:endCondLst>'
    '<p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst></p:cTn>'
    '<p:tgtEl><p:sndTgt r:embed="rIdEffect" name="effect.wav"/></p:tgtEl></p:cMediaNode></p:audio>'
    '</p:subTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>'
    '</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl>'
    '</p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl>'
    '</p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst><p:bldLst>'
    '<p:bldP spid="904" grpId="0" animBg="1"/></p:bldLst></p:timing>'
)

ONLINE = "https://media.invalid/clip"

# The video `spid` starts with the slide: an after-previous play first in the main sequence.
STARTS = (
    '<p:seq concurrent="1" nextAc="seek"><p:cTn id="902" dur="indefinite" nodeType="mainSeq"><p:childTnLst>'
    '<p:par><p:cTn id="903" fill="hold"><p:stCondLst><p:cond delay="indefinite"/><p:cond evt="onBegin" delay="0">'
    '<p:tn val="902"/></p:cond></p:stCondLst><p:childTnLst><p:par><p:cTn id="904" fill="hold"><p:stCondLst>'
    '<p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="905" presetID="1" presetClass="mediacall" '
    'presetSubtype="0" fill="hold" nodeType="afterEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst>'
    '<p:childTnLst><p:cmd type="call" cmd="playFrom(0.0)"><p:cBhvr><p:cTn id="906" dur="1000" fill="hold"/>'
    '<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:cmd></p:childTnLst></p:cTn></p:par></p:childTnLst>'
    '</p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:prevCondLst>'
    '<p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst>'
    '<p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>'
)

TRANSITION_SOUND = (
    '<p:transition><p:sndAc><p:stSnd loop="1"><p:snd r:embed="rIdChime" name="chime.wav"/>'
    "</p:stSnd></p:sndAc></p:transition>"
)


# The mockup's slide is 2560 points wide for the slide's 12192000 EMU.
EMU = 4762.5


def emu(points):
    return round(points * EMU)


def box(x, y, w, h):
    return f'<a:xfrm><a:off x="{emu(x)}" y="{emu(y)}"/><a:ext cx="{emu(w)}" cy="{emu(h)}"/></a:xfrm>'


def text_box(sid, name, rect, paragraphs, size, color, bold=False, spacing=None, extra=""):
    """A text box with no insets whose lines are `paragraphs`, `size` in hundredths of a point and `spacing` the exact line height in hundredths of a point."""
    gap = f"<a:lnSpc><a:spcPts val=\"{spacing}\"/></a:lnSpc>" if spacing else ""
    b = ' b="1"' if bold else ""
    paras = "".join(
        f'<a:p><a:pPr algn="l">{gap}</a:pPr><a:r><a:rPr lang="ko-KR" sz="{size}"{b} dirty="0">'
        f'<a:solidFill><a:srgbClr val="{color}"/></a:solidFill></a:rPr><a:t>{t}</a:t></a:r></a:p>'
        for t in paragraphs
    )
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="{name}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{box(*rect)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        '<p:txBody><a:bodyPr wrap="none" lIns="0" tIns="0" rIns="0" bIns="0" anchor="t"><a:noAutofit/></a:bodyPr>'
        f"<a:lstStyle/>{paras}</p:txBody></p:sp>"
    )


FRAME_VIDEO = (640, 360, 1280, 720)


def frame_slide(text, name):
    """The media slide (4) reduced to the content of the mockup's frame `name`."""
    head_end = text.index("</p:grpSpPr>") + len("</p:grpSpPr>")
    head, tail = text[:head_end], text[text.index("</p:spTree>"):]
    title = text_box(910, "Title", (179.5, 116, 600, 106), ["분기 소개"], 3340, "1F2A37", bold=True, spacing=3960)
    if name == "cameo":
        bullets = text_box(
            911, "Bullets", (179, 303.5, 1500, 216), ["• 4분기 매출 412억", "• 신규 고객 1,240곳", "• 해지율 2.1%"],
            1838, "1F2A37", spacing=2700,
        )
        cameo = CAMEO.replace("</p:spTree>", "").replace(
            '<a:xfrm><a:off x="9000000" y="4500000"/><a:ext cx="2160000" cy="1620000"/></a:xfrm>',
            box(1880, 880, 480, 480),
        )
        return head + title + bullets + cameo + tail
    if name == "highlight":
        button = BUTTON.replace("</p:spTree>", "").replace(
            '<a:xfrm><a:off x="9000000" y="5040000"/><a:ext cx="2160000" cy="720000"/></a:xfrm>',
            box(1840, 1100, 520, 140),
        ).replace('<a:avLst/>', '<a:avLst><a:gd name="adj" fmla="val 50000"/></a:avLst>', 1)
        label = (
            '<p:txBody><a:bodyPr anchor="ctr"><a:noAutofit/></a:bodyPr><a:lstStyle/><a:p><a:pPr algn="ctr"/>'
            '<a:r><a:rPr lang="ko-KR" sz="1800" dirty="0"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>'
            "</a:rPr><a:t>자세히 보기</a:t></a:r></a:p></p:txBody>"
        )
        button = button.replace("</p:spPr></p:sp>", "</p:spPr>" + label + "</p:sp>")
        return head + title + button + tail
    # captions and linked: the video at the frame's rectangle.
    video = re.search(r"<p:pic>(?:(?!</p:pic>).)*?<a:videoFile.*?</p:pic>", text, re.S)
    if video is None:
        raise SystemExit("slide 4 has no video picture")
    moved = re.sub(r"<a:xfrm>.*?</a:xfrm>", box(*FRAME_VIDEO), video.group(0), count=1, flags=re.S)
    moved = re.sub(r'<a:blip r:embed="[^"]+"', '<a:blip r:embed="rIdPoster"', moved, count=1)
    return head + title + moved + tail


def poster(w=640, h=360):
    """The poster of the frames' video, a PNG of the mockup's `.vm-video`: a 160 degree gradient
    from #3B4A5A through #1D2630 at 60 % to #0F141A, under a shade from clear to 35 % black over
    its lower 38 %."""
    stops = [(0.0, (0x3B, 0x4A, 0x5A)), (0.6, (0x1D, 0x26, 0x30)), (1.0, (0x0F, 0x14, 0x1A))]
    angle = math.radians(160)
    dx, dy = math.sin(angle), -math.cos(angle)
    length = abs(w * dx) + abs(h * dy)
    rows = bytearray()
    for y in range(h):
        rows.append(0)
        for x in range(w):
            t = min(1.0, max(0.0, ((x + 0.5 - w / 2) * dx + (y + 0.5 - h / 2) * dy) / length + 0.5))
            for (t0, c0), (t1, c1) in zip(stops, stops[1:]):
                if t <= t1:
                    k = (t - t0) / (t1 - t0)
                    colour = [c0[i] + (c1[i] - c0[i]) * k for i in range(3)]
                    break
            shade = max(0.0, ((y + 0.5) / h - 0.62) / 0.38) * 0.35
            rows += bytes(round(c * (1 - shade)) for c in colour)

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(bytes(rows), 9))
        + chunk(b"IEND", b"")
    )


def wav(ms, hz):
    """A mono 16-bit WAV of a sine-free square tone `ms` long at `hz`."""
    out = io.BytesIO()
    rate = 22050
    with wave.open(out, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(rate)
        frames = bytearray()
        period = max(1, rate // hz)
        for i in range(rate * ms // 1000):
            frames += struct.pack("<h", 6000 if (i // (period // 2 or 1)) % 2 else -6000)
        w.writeframes(bytes(frames))
    return out.getvalue()


def gif():
    """A 2 by 2 GIF of red then green, 50 hundredths of a second each, looping without end."""
    header = b"GIF89a" + struct.pack("<HHBBB", 2, 2, 0xF0, 0, 0)
    palette = bytes([255, 0, 0, 0, 255, 0])
    loop = b"\x21\xff\x0bNETSCAPE2.0\x03\x01\x00\x00\x00"
    frames = b""
    for index in (0, 1):
        control = b"\x21\xf9\x04\x00" + struct.pack("<H", 50) + b"\x00\x00"
        descriptor = b"\x2c" + struct.pack("<HHHH", 0, 0, 2, 2) + b"\x00"
        # LZW, minimum code size 2: each pixel after a clear code, so every code stays 3 bits.
        codes = [4, index, 4, index, 4, index, 4, index, 5]
        bits, value, n = b"", 0, 0
        for code in codes:
            value |= code << n
            n += 3
        data = value.to_bytes((n + 7) // 8, "little")
        frames += control + descriptor + b"\x02" + bytes([len(data)]) + data + b"\x00"
    return header + palette + loop + frames + b"\x3b"


def add_rel(rels, rid, kind, target, external=False):
    mode = ' TargetMode="External"' if external else ""
    return rels.replace(
        "</Relationships>",
        f'<Relationship Id="{rid}" Type="{kind}" Target="{target}"{mode}/></Relationships>',
    )


def add_default(types, ext, content):
    if f'Extension="{ext}"' in types:
        return types
    return types.replace(
        "<Default ", f'<Default Extension="{ext}" ContentType="{content}"/><Default ', 1
    )


def first(text, n):
    """The presentation part `text` with its slide `n`, from 1, moved to the front, in its first section."""
    ids = re.search(r"<p:sldIdLst>(.*?)</p:sldIdLst>", text, re.S)
    slides = re.findall(r"<p:sldId\b[^>]*?/>", ids.group(1)) if ids else []
    if len(slides) < n:
        raise SystemExit(f"the example has {len(slides)} slides, not {n}")
    moved = [slides[n - 1], *slides[: n - 1], *slides[n:]]
    text = text[: ids.start(1)] + "".join(moved) + text[ids.end(1) :]
    # The sections list the slides in their order too.
    slide = re.search(r'\bid="(\d+)"', slides[n - 1]).group(1)
    entry = f'<p14:sldId id="{slide}"/>'
    if text.count(entry) != 1:
        raise SystemExit(f"slide {n} of the example stands in {text.count(entry)} sections, not one")
    return text.replace(entry, "").replace("<p14:sldIdLst>", "<p14:sldIdLst>" + entry, 1)


def write(source, out, name):
    path = os.path.join(out, f"{name}.pptx")
    frame = name.startswith("frame-")
    name = name.removeprefix("frame-")
    extra = {}
    with zipfile.ZipFile(source) as zin, zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            text = None
            if item.filename == "ppt/slides/slide4.xml":
                text = data.decode()
                if frame:
                    text = frame_slide(text, name)
                text = text.replace(
                    "</a:xfrm></p:spPr></p:pic>",
                    '</a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>',
                )
                if name != "once":
                    text = re.sub(r"(<p:video><p:cMediaNode[^>]*><p:cTn )", r'\1repeatCount="indefinite" ', text, count=1)
                if name == "captions":
                    text = text.replace(
                        '<p14:media r:embed="rIdA5"/>',
                        '<p14:media r:embed="rIdA5"><p14:extLst><p:ext uri="{3AFAAA56-56D3-431D-BCD4-E75A35582382}">'
                        '<p173:tracksInfo xmlns:p173="http://schemas.microsoft.com/office/powerpoint/2017/3/main" displayLoc="media">'
                        '<p173:trackLst><p173:track id="{6F9619FF-8B86-D011-B42D-00C04FC964FF}" label="English" lang="en-US" r:embed="rIdTrack"/>'
                        "</p173:trackLst></p173:tracksInfo></p:ext></p14:extLst></p14:media>",
                        1,
                    )
                elif name == "cameo" and not frame:
                    text = text.replace("</p:spTree>", CAMEO, 1)
                elif name == "highlight" and not frame:
                    text = text.replace("</p:spTree>", BUTTON, 1)
                elif name == "linked":
                    text = text.replace('<p14:media r:embed="rIdA5"/>', '<p14:media r:link="rIdGone"/>', 1)
                elif name == "online":
                    text = text.replace('<p14:media r:embed="rIdA5"/>', '<p14:media r:link="rIdOnline"/>', 1)
                    video = re.search(r'<p:video>.*?<p:spTgt spid="([^"]+)"', text, re.S)
                    if video is None or text.count("<p:childTnLst>") == 0:
                        raise SystemExit("slide 4 has no video node")
                    text = text.replace("<p:childTnLst>", "<p:childTnLst>" + STARTS.format(spid=video.group(1)), 1)
                elif name == "bookmarks":
                    text = text.replace(
                        '<p14:media r:embed="rIdA5"/>',
                        '<p14:media r:embed="rIdA5"><p14:bmkLst><p14:bmk name="Early" time="250"/>'
                        '<p14:bmk name="Late" time="750"/></p14:bmkLst></p14:media>',
                        1,
                    )
                elif name == "gif":
                    text = text.replace("</p:spTree>", GIF_PICTURE, 1)
            elif item.filename == "ppt/slides/_rels/slide4.xml.rels":
                text = data.decode()
                if frame and name in ("captions", "linked"):
                    text = add_rel(text, "rIdPoster", IMAGE, "../media/poster.png")
                    extra["ppt/media/poster.png"] = poster()
                if name == "captions":
                    text = add_rel(text, "rIdTrack", TRACK, "../media/captions.vtt")
                    extra["ppt/media/captions.vtt"] = (FRAME_CUE if frame else CUE).encode()
                elif name == "highlight":
                    text = add_rel(text, "rIdClick", AUDIO, "../media/click.wav")
                    extra["ppt/media/click.wav"] = wav(3000, 880)
                elif name == "linked":
                    text = add_rel(text, "rIdGone", MEDIA, "intro.mov", external=True)
                    text = text.replace('Target="../media/clip.mp4"/>', 'Target="intro.mov" TargetMode="External"/>', 1)
                elif name == "online":
                    text = add_rel(text, "rIdOnline", MEDIA, ONLINE, external=True)
                    text = text.replace('Target="../media/clip.mp4"/>', f'Target="{ONLINE}" TargetMode="External"/>', 1)
                elif name == "gif":
                    text = add_rel(text, "rIdBlink", IMAGE, "../media/blink.gif")
                    extra["ppt/media/blink.gif"] = gif()
            elif item.filename == "ppt/slides/slide5.xml" and name == "transition":
                text = data.decode()
                at = text.index("</p:clrMapOvr>") + len("</p:clrMapOvr>") if "</p:clrMapOvr>" in text else text.index("</p:cSld>") + len("</p:cSld>")
                text = text[:at] + TRANSITION_SOUND + text[at:]
            elif item.filename == "ppt/slides/slide5.xml" and name in ("effect-sound", "first-sound"):
                text = data.decode()
                if "<p:timing" in text:
                    raise SystemExit("slide 5 of the example has a timing of its own")
                text = text.replace("</p:spTree>", EFFECT_BOX, 1)
                at = text.index("</p:clrMapOvr>") + len("</p:clrMapOvr>") if "</p:clrMapOvr>" in text else text.index("</p:cSld>") + len("</p:cSld>")
                text = text[:at] + EFFECT_SOUND + text[at:]
            elif item.filename == "ppt/slides/_rels/slide5.xml.rels" and name in ("effect-sound", "first-sound"):
                text = add_rel(data.decode(), "rIdEffect", AUDIO, "../media/effect.wav")
                extra["ppt/media/effect.wav"] = wav(3000, 550)
            elif item.filename == "ppt/slides/_rels/slide5.xml.rels" and name == "transition":
                text = add_rel(data.decode(), "rIdChime", AUDIO, "../media/chime.wav")
                extra["ppt/media/chime.wav"] = wav(400, 660)
            elif item.filename == "ppt/presentation.xml" and name == "first-sound":
                text = first(data.decode(), 5)
            elif item.filename == "[Content_Types].xml":
                text = data.decode()
                for ext, content in (("vtt", "text/vtt"), ("wav", "audio/wav"), ("gif", "image/gif")):
                    text = add_default(text, ext, content)
            zout.writestr(item, text.encode() if text is not None else data)
        for part, data in extra.items():
            zout.writestr(part, data)
    print(name if not frame else "frame-" + name)


def main():
    source, out = sys.argv[1], sys.argv[2]
    os.makedirs(out, exist_ok=True)
    for name in ("plain", "once", "captions", "cameo", "highlight", "linked", "online", "bookmarks", "gif", "transition", "effect-sound", "first-sound", "frame-captions", "frame-cameo", "frame-highlight", "frame-linked"):
        write(source, out, name)


if __name__ == "__main__":
    main()
