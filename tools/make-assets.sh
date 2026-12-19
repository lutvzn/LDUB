#!/bin/sh
# Rasterize the original SVG artwork to 128x128 PNGs and record asset hashes.
# Run inside the build container: tools/in-container tools/make-assets.sh
set -e
cd "$(dirname "$0")/../assets"
for f in svg/*.svg; do
    n=$(basename "$f" .svg)
    rsvg-convert -w 128 -h 128 -o "png/$n.png" "$f"
done
sha256sum svg/*.svg png/*.png > SHA256SUMS
rsvg-convert --version > RASTERIZER
