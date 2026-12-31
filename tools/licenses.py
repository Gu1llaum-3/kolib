#!/usr/bin/env python3
"""Gathers the licences of every library built into Kolib. Usage: licenses.py RUST_TARGET OUTPUT_FILE"""
import json, re, subprocess, sys
from pathlib import Path

target, output = sys.argv[1], Path(sys.argv[2])
NOTICE = re.compile(r"^(un)?(licen[sc]e|copying|copyright|notice|ftl|gplv2|readme\.ijg)", re.I)


def cargo(*args):
    return subprocess.check_output(["cargo", *args], text=True)


# The reading engine and its libraries, at the versions `build_engine.sh` asks for.
found = []
for name, commit in re.findall(r"^fetch (\w+) \S+ ([0-9a-f]{40})", Path("tools/build_engine.sh").read_text(), re.M):
    source = next(Path("target/engine/sources").glob(f"{name}-{commit}*"))
    found.append((f"{name} {commit[:12]}", "see below", source))
packages = {(p["name"], p["version"]): p for p in json.loads(cargo("metadata", "--format-version=1", "--locked"))["packages"]}
lines = cargo("tree", "--locked", "--target", target, "-e", "normal,no-proc-macro", "--prefix", "none", "-f", "{p}").splitlines()
for name, version in sorted({tuple(line.split()[:2]) for line in lines if line}):
    p = packages[name, version.lstrip("v")]
    if name != "kolib":
        found.append((f"{name} {p['version']}", f"{p['license']}, {p['repository']}", Path(p["manifest_path"]).parent))

texts = {}
for name, _, source in found:
    # FreeType keeps its licences one level down.
    for d in (source, source / "docs"):
        for f in sorted(d.iterdir()) if d.is_dir() else ():
            if f.is_file() and NOTICE.search(f.name):
                texts.setdefault(f.read_text(errors="replace").strip(), []).append(f"{name}: {f.name}")
rule = "=" * 80
with output.open("w") as o:
    o.write("Kolib contains these libraries, under these licences. The texts follow.\n\n")
    o.writelines(f"{name}: {licence}\n" for name, licence, _ in found)
    for text, names in texts.items():
        o.write(f"\n{rule}\n" + "\n".join(names) + f"\n{rule}\n\n{text}\n")
print(len(found), "libraries,", len(texts), "licence texts")
