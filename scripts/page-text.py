#!/usr/bin/env python3
"""Writes the text the web page shows before the viewer runs, as JSON, for scripts/build-web.sh.

    python3 scripts/page-text.py <strings folder> <l10n lib.rs> <key prefix>...

The text is the viewer's own resources (`<strings folder>/<language>/*.ftl`): every message, and
every attribute of it (`<key>.<attribute>`), whose key starts with one of the prefixes, in every
language folder. A placeable `{ $name }` is written `{name}` for the page to fill. The fallback
language is the one `slideglance-l10n` names as `FALLBACK`. A message that does not read as a
plain line with placeables (selectors, functions, terms, references, multiline values), or a
language that lacks one of the fallback's keys, stops the build: the page would show something
the viewer does not.

Output: {"fallback": "en", "languages": ["en", "ko"], "text": {"<tag>": {"<key>": "<text>"}}}
"""

import json
import re
import sys
from pathlib import Path

PLACEABLE = re.compile(r"\{\s*\$([a-z][a-z0-9_-]*)\s*\}")
MESSAGE = re.compile(r"^([a-z][a-z0-9-]*)\s*=\s*(.*)$")
ATTRIBUTE = re.compile(r"^\s+\.([a-z][a-z0-9-]*)\s*=\s*(.*)$")


def plain(key, value, path):
    """`value` with its placeables written `{name}`, or a stop when it is not plain."""
    text = PLACEABLE.sub(lambda m: "{" + m.group(1) + "}", value)
    if "{" in PLACEABLE.sub("", value) or "}" in PLACEABLE.sub("", value):
        sys.exit(f"page-text: {path}: {key} is not plain text with placeables: {value}")
    if not text:
        sys.exit(f"page-text: {path}: {key} is empty or multiline")
    return text


def read(folder, prefixes):
    """The messages of the `.ftl` files in `folder` whose keys start with one of `prefixes`."""
    out = {}
    for path in sorted(folder.glob("*.ftl")):
        message = None
        for line in path.read_text(encoding="utf-8").splitlines():
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            m = MESSAGE.match(line)
            if m:
                message = m.group(1)
                if message.startswith(prefixes):
                    out[message] = plain(message, m.group(2).strip(), path)
                continue
            a = ATTRIBUTE.match(line)
            if a and message and message.startswith(prefixes):
                key = f"{message}.{a.group(1)}"
                out[key] = plain(key, a.group(2).strip(), path)
            elif message and message.startswith(prefixes):
                sys.exit(f"page-text: {path}: {message} continues on another line")
    return out


def fallback(lib):
    """The tag of `slideglance-l10n`'s FALLBACK, read from its source."""
    source = lib.read_text(encoding="utf-8")
    name = re.search(r"pub const FALLBACK: Language = Language::(\w+);", source)
    if not name:
        sys.exit(f"page-text: {lib} names no FALLBACK")
    tag = re.search(rf"Language::{name.group(1)} => \"([a-zA-Z-]+)\",", source)
    if not tag:
        sys.exit(f"page-text: {lib} gives Language::{name.group(1)} no tag")
    return tag.group(1)


def main():
    if len(sys.argv) < 4:
        sys.exit(__doc__.splitlines()[2].strip())
    strings, lib = Path(sys.argv[1]), Path(sys.argv[2])
    prefixes = tuple(sys.argv[3:])
    text = {
        folder.name: read(folder, prefixes)
        for folder in sorted(p for p in strings.iterdir() if p.is_dir())
    }
    first = fallback(lib)
    if first not in text or not text[first]:
        sys.exit(f"page-text: no {first} text under {strings} for {prefixes}")
    for tag, messages in text.items():
        missing = sorted(set(text[first]) - set(messages))
        if missing:
            sys.exit(f"page-text: {tag} lacks {', '.join(missing)}")
    json.dump(
        {"fallback": first, "languages": sorted(text), "text": text},
        sys.stdout,
        ensure_ascii=False,
        sort_keys=True,
    )


if __name__ == "__main__":
    main()
