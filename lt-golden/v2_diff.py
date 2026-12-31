#!/usr/bin/env python3
"""Field-by-field diff of two /v2/check response files (one JSON object per
line). Volatile envelope fields are excluded."""
import json
import sys

java_path, rust_path = sys.argv[1], sys.argv[2]
MAX = int(sys.argv[3]) if len(sys.argv) > 3 else 10

EXCLUDE = {
    "software.version",
    "software.buildDate",
    "language.detectedLanguage.confidence",
    "language.detectedLanguage.source",
}


def flatten(obj, prefix=""):
    out = {}
    if isinstance(obj, dict):
        for k, v in obj.items():
            out.update(flatten(v, f"{prefix}{k}." if prefix else f"{k}."))
    elif isinstance(obj, list):
        for i, v in enumerate(obj):
            out.update(flatten(v, f"{prefix}{i}."))
    else:
        out[prefix.rstrip(".")] = obj
    return out


java = [json.loads(l) for l in open(java_path)]
rust = [json.loads(l) for l in open(rust_path)]
assert len(java) == len(rust), f"{len(java)} vs {len(rust)} lines"

differing = 0
for i, (j, r) in enumerate(zip(java, rust)):
    fj = {k: v for k, v in flatten(j).items() if k not in EXCLUDE}
    fr = {k: v for k, v in flatten(r).items() if k not in EXCLUDE}
    if fj == fr:
        continue
    differing += 1
    if differing <= MAX:
        print(f"text {i}:")
        keys = sorted(set(fj) | set(fr))
        for k in keys:
            if fj.get(k, "<missing>") != fr.get(k, "<missing>"):
                print(f"  {k}\n    java: {fj.get(k, '<missing>')!r}\n    rust: {fr.get(k, '<missing>')!r}")
print(f"{len(java) - differing}/{len(java)} identical, {differing} differ")
