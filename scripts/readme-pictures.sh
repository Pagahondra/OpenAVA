#!/usr/bin/env bash
# Renders the pictures of the README into docs/images, from invented data.
# Needs ImageMagick (magick) and Poppler (pdftoppm).
# A picture that changed needs a new entry in .github/allowed-files.txt, see docs/REPOSITORY.md.
set -euo pipefail

cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

OPENAVA_PICTURES="$work" cargo test -p openava-gui --test pictures -- --ignored for_the_readme

# The first two pages of the offer beside each other, as large as the other pictures.
pdftoppm -r 100 -l 2 -png "$work/offer.pdf" "$work/page"
rm "$work/offer.pdf"
magick "$work"/page-*.png -resize x1130 -bordercolor '#c9d1cf' -border 1 "$work/sheet-%d.png"
magick -size 2040x1230 'xc:#e2e8e6' \
    "$work/sheet-0.png" -gravity west -geometry +140+0 -composite \
    "$work/sheet-1.png" -gravity east -geometry +140+0 -composite "$work/pdf.png"

for name in lv lv-dark import tender offer pdf catalogue; do
    # 256 colours are enough for a window and make the files a third as large.
    magick "$work/$name.png" -strip +dither -colors 256 -define png:exclude-chunks=date,time "PNG8:docs/images/$name.png"
done
ls -l docs/images
