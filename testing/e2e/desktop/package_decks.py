"""Writes the decks of the damaged-package scenarios (unlocking.mjs, hiding.mjs) from a PPTX.

Usage: python3 -I package_decks.py <kind> <source.pptx> <out-file>

kind `damaged`: the package with its central directory lost, so only the local headers of its
entries are left to read. kind `signed`: the package with a digital signature over its slide parts
(SHA-256 digests of each slide part, in a signature part and its origin). kind `old`: a compound
file that holds the `PP40` stream of a PowerPoint 4.0 presentation and no `PowerPoint Document`,
which is no format the viewer reads (`source.pptx` is not read).
"""

import base64
import hashlib
import struct
import sys
import zipfile

ORIGIN = "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/origin"
SIGNATURE = "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/signature"


def damaged(source, out):
    data = open(source, "rb").read()
    end = data.rfind(b"PK\x05\x06")
    directory = struct.unpack_from("<I", data, end + 16)[0]
    open(out, "wb").write(data[:directory])


def signed(source, out):
    parts = []
    with zipfile.ZipFile(source) as z:
        for info in z.infolist():
            parts.append((info.filename, z.read(info.filename)))
    references = ""
    for name, data in parts:
        if name.startswith("ppt/slides/slide") and name.endswith(".xml"):
            digest = base64.b64encode(hashlib.sha256(data).digest()).decode()
            references += (
                f'<Reference URI="/{name}?ContentType=application/vnd.openxmlformats-officedocument.presentationml.slide+xml">'
                '<DigestMethod Algorithm="http://www.w3.org/2001/04/xmlenc#sha256"/>'
                f"<DigestValue>{digest}</DigestValue></Reference>"
            )
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in parts:
            if name == "[Content_Types].xml":
                data = data.decode().replace(
                    "</Types>",
                    '<Default Extension="sigs" ContentType="application/vnd.openxmlformats-package.digital-signature-origin"/>'
                    '<Override PartName="/_xmlsignatures/sig1.xml" ContentType="application/vnd.openxmlformats-package.digital-signature-xmlsignature+xml"/>'
                    "</Types>",
                ).encode()
            elif name == "_rels/.rels":
                data = data.decode().replace(
                    "</Relationships>",
                    f'<Relationship Id="rIdSig" Type="{ORIGIN}" Target="_xmlsignatures/origin.sigs"/></Relationships>',
                ).encode()
            z.writestr(name, data)
        z.writestr("_xmlsignatures/origin.sigs", b"")
        z.writestr(
            "_xmlsignatures/_rels/origin.sigs.rels",
            '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
            '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
            f'<Relationship Id="rId1" Type="{SIGNATURE}" Target="sig1.xml"/></Relationships>',
        )
        z.writestr(
            "_xmlsignatures/sig1.xml",
            '<Signature xmlns="http://www.w3.org/2000/09/xmldsig#" Id="idPackageSignature">'
            f'<Object Id="idPackageObject"><Manifest>{references}</Manifest></Object></Signature>',
        )


def entry(name, kind, left, right, child, start, size):
    raw = name.encode("utf-16-le")
    out = raw.ljust(64, b"\0")
    out += struct.pack("<HBB", len(raw) + 2 if name else 0, kind, 1)
    out += struct.pack("<III", left, right, child)
    out += b"\0" * 16 + struct.pack("<I", 0) + b"\0" * 16
    out += struct.pack("<IQ", start, size)
    return out


def old(_source, out):
    free, end_of_chain, fat_sector, no_stream = 0xFFFFFFFF, 0xFFFFFFFE, 0xFFFFFFFD, 0xFFFFFFFF
    data_sectors = 8  # a 4096-byte stream, which is no mini stream
    directory_sector, fat_sector_number = data_sectors, data_sectors + 1
    header = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1" + b"\0" * 16
    header += struct.pack("<HHHHH", 0x3E, 3, 0xFFFE, 9, 6) + b"\0" * 6
    header += struct.pack("<IIIIIIII", 0, 1, directory_sector, 0, 4096, end_of_chain, 0, end_of_chain)
    header += struct.pack("<I", 0)
    difat = [fat_sector_number] + [free] * 108
    header += struct.pack("<109I", *difat)
    fat = [i + 1 for i in range(data_sectors - 1)] + [end_of_chain, end_of_chain, fat_sector]
    fat += [free] * (128 - len(fat))
    directory = entry("Root Entry", 5, no_stream, no_stream, 1, end_of_chain, 0)
    directory += entry("PP40", 2, no_stream, no_stream, no_stream, 0, 4096)
    directory += entry("", 0, no_stream, no_stream, no_stream, 0, 0) * 2
    body = b"\0" * (data_sectors * 512) + directory + struct.pack("<128I", *fat)
    open(out, "wb").write(header + body)


if __name__ == "__main__":
    kind, source, out = sys.argv[1:4]
    {"damaged": damaged, "signed": signed, "old": old}[kind](source, out)
