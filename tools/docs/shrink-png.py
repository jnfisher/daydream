#!/usr/bin/env python3
"""Shrinks the docs site's screenshots to 256-colour PNGs, as the README's are (about a third
of the size, and the same to the eye for flat UI). Usage: shrink-png.py FOLDER... (needs Pillow).
A picture already in 256 colours is left alone, so running it twice changes nothing."""
import sys
from pathlib import Path

from PIL import Image

for folder in sys.argv[1:]:
    for p in sorted(Path(folder).glob("*.png")):
        im = Image.open(p)
        if im.mode == "P":
            continue
        q = im.convert("RGB").quantize(colors=256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
        q.save(p, optimize=True)
        print(f"{p.name}: {p.stat().st_size // 1024} KB")
