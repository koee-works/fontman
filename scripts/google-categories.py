#!/usr/bin/env python3
"""Rebuild crates/font-core/src/google-categories.txt: each Google family's
category, from a checkout of github.com/google/fonts.

    python3 scripts/google-categories.py path/to/google/fonts
"""
import re
import sys
from pathlib import Path

KINDS = {"SANS_SERIF": "sans-serif", "SERIF": "serif", "DISPLAY": "display",
         "HANDWRITING": "handwriting", "MONOSPACE": "monospace"}
OUT = Path(__file__).parent.parent / "crates/font-core/src/google-categories.txt"

groups = {k: set() for k in KINDS.values()}
for licence in ("ofl", "apache", "ufl"):
    for meta in Path(sys.argv[1], licence).glob("*/METADATA.pb"):
        text = meta.read_text(encoding="utf-8")
        name = re.search(r'^name: "([^"]+)"', text, re.M)
        kind = re.search(r'^category: "([^"]+)"', text, re.M)
        if name and kind and kind[1] in KINDS:
            groups[KINDS[kind[1]]].add(name[1].lower())

with OUT.open("w", encoding="utf-8", newline="\n") as f:
    for kind, names in groups.items():
        f.write(f"# {kind}\n")
        f.writelines(f"{n}\n" for n in sorted(names))
print({k: len(v) for k, v in groups.items()})
