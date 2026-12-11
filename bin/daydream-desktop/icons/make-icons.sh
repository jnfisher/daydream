#!/usr/bin/env bash
# Makes the app's icons from icon.svg: the PNGs Tauri's bundler and Linux use, icon.ico for
# Windows and icon.icns for macOS. Needs rsvg-convert (librsvg) and Python's Pillow. The
# outputs are committed, so building the app needs neither; run this after changing icon.svg.
set -euo pipefail
cd "$(dirname "$0")"
for s in 32 128 256 512 1024; do rsvg-convert -w "$s" -h "$s" icon.svg -o "/tmp/daydream-icon-$s.png"; done
cp /tmp/daydream-icon-32.png 32x32.png
cp /tmp/daydream-icon-128.png 128x128.png
cp /tmp/daydream-icon-256.png 128x128@2x.png
cp /tmp/daydream-icon-512.png icon.png
python3 - <<'PY'
from PIL import Image
big = Image.open('/tmp/daydream-icon-1024.png')
big.save('icon.ico', sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
big.save('icon.icns')
PY
ls -l
