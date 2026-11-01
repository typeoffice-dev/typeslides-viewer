"""Writes the media decks the media scenarios open (media.mjs, web/scenarios.mjs): the example
presentation exported to a PPTX, then one copy per media feature on its media slide (4). The
example's video and sound pictures state no geometry, so PowerPoint draws them nowhere and nothing
on the slide can be pressed; every copy gives them a rectangle. The video is a second long, so every
copy repeats it until it is stopped (`repeatCount="indefinite"` on its media node), which leaves a
scenario time to act on it:

- plain: the media slide as the example has it, its video and sound drawn;

- captions: the video carries a WebVTT caption track (p173:tracksInfo) whose one cue covers its
  whole first minute;
- cameo: a cameo placeholder (p232:cameo) at the slide's lower right;
- highlight: a button whose click is highlighted (highlightClick) and plays a sound (a:snd);
- linked: the video's media is linked to a file that is not there (r:link);
- bookmarks: the one-second video carries bookmarks at 250 and 750 ms (p14:bmkLst);
- gif: an animated GIF of red and green, half a second each, beside the video;
- transition: slide 5 comes in with a sound (p:sndAc) that repeats until the next sound event.

Usage: python3 -I media_decks.py <deck.pptx> <out-dir>. Prints the decks written, one name per
line.
"""

import io
import os
import re
import struct
import sys
import wave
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

TRANSITION_SOUND = (
    '<p:transition><p:sndAc><p:stSnd loop="1"><p:snd r:embed="rIdChime" name="chime.wav"/>'
    "</p:stSnd></p:sndAc></p:transition>"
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


def write(source, out, name):
    path = os.path.join(out, f"{name}.pptx")
    extra = {}
    with zipfile.ZipFile(source) as zin, zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            text = None
            if item.filename == "ppt/slides/slide4.xml":
                text = data.decode()
                text = text.replace(
                    "</a:xfrm></p:spPr></p:pic>",
                    '</a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>',
                )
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
                elif name == "cameo":
                    text = text.replace("</p:spTree>", CAMEO, 1)
                elif name == "highlight":
                    text = text.replace("</p:spTree>", BUTTON, 1)
                elif name == "linked":
                    text = text.replace('<p14:media r:embed="rIdA5"/>', '<p14:media r:link="rIdGone"/>', 1)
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
                if name == "captions":
                    text = add_rel(text, "rIdTrack", TRACK, "../media/captions.vtt")
                    extra["ppt/media/captions.vtt"] = CUE.encode()
                elif name == "highlight":
                    text = add_rel(text, "rIdClick", AUDIO, "../media/click.wav")
                    extra["ppt/media/click.wav"] = wav(3000, 880)
                elif name == "linked":
                    text = add_rel(text, "rIdGone", MEDIA, "intro.mov", external=True)
                    text = text.replace('Target="../media/clip.mp4"/>', 'Target="intro.mov" TargetMode="External"/>', 1)
                elif name == "gif":
                    text = add_rel(text, "rIdBlink", IMAGE, "../media/blink.gif")
                    extra["ppt/media/blink.gif"] = gif()
            elif item.filename == "ppt/slides/slide5.xml" and name == "transition":
                text = data.decode()
                at = text.index("</p:clrMapOvr>") + len("</p:clrMapOvr>") if "</p:clrMapOvr>" in text else text.index("</p:cSld>") + len("</p:cSld>")
                text = text[:at] + TRANSITION_SOUND + text[at:]
            elif item.filename == "ppt/slides/_rels/slide5.xml.rels" and name == "transition":
                text = add_rel(data.decode(), "rIdChime", AUDIO, "../media/chime.wav")
                extra["ppt/media/chime.wav"] = wav(400, 660)
            elif item.filename == "[Content_Types].xml":
                text = data.decode()
                for ext, content in (("vtt", "text/vtt"), ("wav", "audio/wav"), ("gif", "image/gif")):
                    text = add_default(text, ext, content)
            zout.writestr(item, text.encode() if text is not None else data)
        for part, data in extra.items():
            zout.writestr(part, data)
    print(name)


def main():
    source, out = sys.argv[1], sys.argv[2]
    os.makedirs(out, exist_ok=True)
    for name in ("plain", "captions", "cameo", "highlight", "linked", "bookmarks", "gif", "transition"):
        write(source, out, name)


if __name__ == "__main__":
    main()
