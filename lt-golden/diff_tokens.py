#!/usr/bin/env python3
"""Diff two oracle token dumps line by line, with a readable report.

usage: diff_tokens.py JAVA.jsonl RUST.jsonl [--max N]
Each line is one text: [[token, [[lemma, POS], ...], flags, [chunks]], ...] per sentence.
"""
import json, sys, argparse

p = argparse.ArgumentParser()
p.add_argument("java")
p.add_argument("rust")
p.add_argument("--max", type=int, default=10)
a = p.parse_args()

def load(path):
    with open(path) as f:
        return [json.loads(line) for line in f if line.strip()]

def token_str(t):
    tok, readings, flags, chunks = t
    rs = "|".join(f"{l or ''}/{p or ''}" for l, p in readings)
    return f"{tok!r}[{rs}]f{flags}c{chunks}"

def text_str(line):
    return [token_str(t) for s in line for t in s]

java, rust = load(a.java), load(a.rust)
print(f"java: {len(java)} texts, rust: {len(rust)} texts")
if len(java) != len(rust):
    print("TEXT COUNT MISMATCH")
    sys.exit(2)

same = 0
shown = 0
for i, (j, r) in enumerate(zip(java, rust)):
    if j == r:
        same += 1
        continue
    if shown < a.max:
        shown += 1
        jt, rt = text_str(j), text_str(r)
        print(f"\n=== text {i}: {a.java}: {j and len(j)} sentences, rust: {len(r)} sentences")
        # first differing token
        n = max(len(jt), len(rt))
        for k in range(n):
            x = jt[k] if k < len(jt) else "<missing>"
            y = rt[k] if k < len(rt) else "<missing>"
            if x != y:
                print(f"  first diff at flat token {k}:")
                print(f"    java: {x}")
                print(f"    rust: {y}")
                for ctx in range(max(0, k - 2), min(n, k + 2)):
                    print(f"    [{ctx}] java: {jt[ctx] if ctx < len(jt) else '-'}")
                    print(f"    [{ctx}] rust: {rt[ctx] if ctx < len(rt) else '-'}")
                break
if shown == 0:
    print(f"ALL {len(java)} TEXTS IDENTICAL")
else:
    print(f"\n{same}/{len(java)} identical, {len(java) - same} differ")
