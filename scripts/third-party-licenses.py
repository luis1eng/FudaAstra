#!/usr/bin/env python3
"""Writes THIRD-PARTY-LICENSES.txt: the license of every Rust crate built into FudaAstra (Windows and Linux).
Run from the repository root after changing dependencies: python3 scripts/third-party-licenses.py"""
import json, os, subprocess, collections

def deps(target):
    m = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target]))
    pk = {p["id"]: p for p in m["packages"]}
    nodes = {n["id"]: n for n in m["resolve"]["nodes"]}
    root, seen, todo = m["resolve"]["root"], set(), [m["resolve"]["root"]]
    while todo:
        i = todo.pop()
        if i in seen: continue
        seen.add(i)
        # Only what goes into the program: no build scripts' or tests' dependencies
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    return {pk[i]["name"] + " " + pk[i]["version"]: pk[i] for i in seen if i != root}

crates = {**deps("x86_64-pc-windows-msvc"), **deps("x86_64-unknown-linux-gnu")}
texts = collections.defaultdict(list)
for name, p in sorted(crates.items()):
    d = os.path.dirname(p["manifest_path"])
    files = sorted(f for f in os.listdir(d) if f.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE")) and os.path.isfile(os.path.join(d, f)))
    body = "\n\n".join(open(os.path.join(d, f), encoding="utf-8", errors="replace").read().strip() for f in files)
    texts[body or "License: " + (p.get("license") or "see the crate")].append(f"{name} ({p.get('license') or '?'})")
with open("THIRD-PARTY-LICENSES.txt", "w", encoding="utf-8") as o:
    o.write("FudaAstra includes these Rust crates. Each group below shares the license text that follows it.\n\n")
    for body, names in sorted(texts.items(), key=lambda kv: kv[1][0]):
        o.write("=" * 78 + "\n" + "\n".join(names) + "\n" + "-" * 78 + "\n" + body + "\n\n")
print(len(crates), "crates,", len(texts), "license texts")
