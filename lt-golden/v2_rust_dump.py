#!/usr/bin/env python3
"""POST each line of a text file to the Rust /v2/check server; one response
body per line, like LtV2Probe writes them."""
import json
import sys
import urllib.request
import urllib.parse

texts, out_path, port = sys.argv[1], sys.argv[2], sys.argv[3]

with open(texts, encoding="utf-8") as f:
    lines = [l.rstrip("\n") for l in f]

with open(out_path, "w", encoding="utf-8") as out:
    for line in lines:
        body = urllib.parse.urlencode(
            {"text": line, "language": "en-US", "level": "default"}
        ).encode()
        req = urllib.request.Request(
            f"http://127.0.0.1:{port}/v2/check", data=body, method="POST"
        )
        with urllib.request.urlopen(req) as r:
            out.write(r.read().decode("utf-8"))
            out.write("\n")
print(f"wrote {len(lines)} responses")
