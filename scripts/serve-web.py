#!/usr/bin/env python3
"""Serves the folder scripts/build-web.sh writes.

    python3 scripts/serve-web.py <folder> [--bind <address>] [--port <port>]

A file with a `.br` or `.gz` copy beside it is sent as that copy with its Content-Encoding when
the browser accepts it (brotli first), under the original's Content-Type: the module goes out as
`application/wasm`, which streaming compilation needs. Every response is revalidated
(`Cache-Control: no-cache`), so a rebuilt page is taken on the next load.
"""

import argparse
import os
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer

TYPES = {
    ".wasm": "application/wasm",
    ".js": "text/javascript",
    ".html": "text/html; charset=utf-8",
    ".ttf": "font/ttf",
    ".otf": "font/otf",
    ".ttc": "font/collection",
    ".json": "application/json",
}

# The encodings tried, in order, with the suffix of their copy.
ENCODINGS = (("br", ".br"), ("gzip", ".gz"))


class Handler(SimpleHTTPRequestHandler):
    extensions_map = {**SimpleHTTPRequestHandler.extensions_map, **TYPES}

    def end_headers(self):
        self.send_header("Cache-Control", "no-cache")
        super().end_headers()

    def send_head(self):
        path = self.translate_path(self.path)
        if os.path.isfile(path):
            accepted = {
                part.split(";")[0].strip()
                for part in self.headers.get("Accept-Encoding", "").split(",")
            }
            for encoding, suffix in ENCODINGS:
                copy = path + suffix
                if encoding in accepted and os.path.isfile(copy):
                    return self.send_copy(path, copy, encoding)
        return super().send_head()

    def send_copy(self, path, copy, encoding):
        """Opens `copy` and sends the headers of `path` encoded as `encoding`."""
        try:
            f = open(copy, "rb")
        except OSError:
            self.send_error(404, "File not found")
            return None
        self.send_response(200)
        self.send_header("Content-Type", self.guess_type(path))
        self.send_header("Content-Encoding", encoding)
        self.send_header("Vary", "Accept-Encoding")
        self.send_header("Content-Length", str(os.fstat(f.fileno()).st_size))
        self.end_headers()
        return f


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("folder")
    parser.add_argument("--bind", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8766)
    args = parser.parse_args()
    handler = partial(Handler, directory=args.folder)
    with ThreadingHTTPServer((args.bind, args.port), handler) as server:
        server.serve_forever()


if __name__ == "__main__":
    main()
