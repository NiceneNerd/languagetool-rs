#!/usr/bin/env python3
"""Diff two match dumps line by line (one text per line, matches as JSON).

usage: diff_matches.py JAVA.jsonl RUST.jsonl [--max N]
"""
import json, sys, argparse

p = argparse.ArgumentParser()
p.add_argument("java")
p.add_argument("rust")
p.add_argument("--max", type=int, default=5)
a = p.parse_args()

def load(path):
    with open(path) as f:
        return [json.loads(line) for line in f if line.strip()]

def m_str(m):
    return f"{m['rule']}@{m['from']}-{m['to']} msg={m['message']!r} repl={m['replacements']}"

java, rust = load(a.java), load(a.rust)
print(f"java: {len(java)} texts, rust: {len(rust)} texts")
if len(java) != len(rust):
    print("TEXT COUNT MISMATCH")
    sys.exit(2)

same = 0
shown = 0
match_stats = {}
for i, (j, r) in enumerate(zip(java, rust)):
    if j == r:
        same += 1
        continue
    jk = {m_str(m) for m in j}
    rk = {m_str(m) for m in r}
    for k in jk - rk:
        match_stats.setdefault(("java-only", k.split(" msg")[0]), 0)
        match_stats[("java-only", k.split(" msg")[0])] += 1
    for k in rk - jk:
        match_stats.setdefault(("rust-only", k.split(" msg")[0]), 0)
        match_stats[("rust-only", k.split(" msg")[0])] += 1
    if shown < a.max:
        shown += 1
        print(f"\n=== text {i}")
        print("  java:", *("    " + m_str(m) for m in j), sep="\n")
        print("  rust:", *("    " + m_str(m) for m in r), sep="\n")
print(f"\n{same}/{len(java)} identical, {len(java) - same} differ")
top = sorted(match_stats.items(), key=lambda kv: -kv[1])[:15]
for (kind, key), n in top:
    print(f"  {kind} {n:5d}  {key}")
