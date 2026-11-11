"""Copies a wasm module without its DWARF custom sections (names starting with ".debug"), which
a browser would otherwise parse with the module: a test module linking the whole builder carries
hundreds of megabytes of them. Usage: strip-debug.py <in.wasm> <out.wasm>"""

import sys


def leb128(data, at):
    """The unsigned LEB128 number at `at` and the index after it."""
    value = shift = 0
    while True:
        byte = data[at]
        at += 1
        value |= (byte & 0x7F) << shift
        shift += 7
        if byte < 0x80:
            return value, at


def main(source, target):
    data = open(source, "rb").read()
    if data[:4] != b"\0asm":
        sys.exit(f"{source} is not a wasm module")
    out = bytearray(data[:8])
    at = 8
    dropped = 0
    while at < len(data):
        start = at
        section = data[at]
        size, body = leb128(data, at + 1)
        end = body + size
        keep = True
        if section == 0:
            length, name_at = leb128(data, body)
            name = data[name_at : name_at + length]
            keep = not name.startswith(b".debug")
        if keep:
            out += data[start:end]
        else:
            dropped += end - start
        at = end
    open(target, "wb").write(out)
    print(f"dropped {dropped} bytes of debug sections, {len(out)} bytes left")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
