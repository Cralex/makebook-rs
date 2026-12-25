#!/bin/sh
# Rebuild makebook's built-in fonts (crates/makebook/fonts/*.gbf.z) from
# the upstream releases: download, check, convert with `makebook font
# import`, and compress. Needs curl, unzip, shasum, python3 (for zlib) and
# a built makebook (cargo build --release).
set -e
cd "$(dirname "$0")/.."
M=${MAKEBOOK:-./target/release/makebook}
OUT=crates/makebook/fonts
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

fetch() { # url sha256 file
    curl -sSfL "$1" -o "$WORK/$3"
    echo "$2  $WORK/$3" | shasum -a 256 -c - >/dev/null
}

ARK=https://github.com/TakWolf/ark-pixel-font/releases/download/2026.11.10
fetch $ARK/ark-pixel-font-10px-proportional-bdf-v2026.11.10.zip \
    4ff006d3c3566ecc744e5e89bbe3ba7ffbafd7aed7941c54970e47e767324ca5 ark10.zip
fetch $ARK/ark-pixel-font-12px-proportional-bdf-v2026.11.10.zip \
    f8f2880a97acb8347927db683b6934ac6d65ac78ed7121a097420f0e2edb7dfd ark12.zip
fetch https://unifoundry.com/pub/unifont/unifont-18.0.02/font-builds/unifont-18.0.02.bdf.gz \
    3d73068bacf35522cd5f6d13bdc7491f933e320a7c04662162b61b05700085aa unifont.bdf.gz
unzip -q -o "$WORK/ark10.zip" ark-pixel-10px-proportional-latin.bdf -d "$WORK"
unzip -q -o "$WORK/ark12.zip" ark-pixel-12px-proportional-latin.bdf -d "$WORK"
gunzip -f "$WORK/unifont.bdf.gz"

# Both sizes keep the font's own line (10px: ascent 11, 14 rows; 12px:
# ascent 13, 16 rows): a shorter one cuts off cedillas or Å's ring. Only
# letters with two stacked accents (Vietnamese Ấ, for one) lose pixels.
$M font import "$WORK/ark-pixel-10px-proportional-latin.bdf" "$WORK/ark10.gbf" --name "Ark Pixel 10px" --ascent 11 --height 14
$M font import "$WORK/ark-pixel-12px-proportional-latin.bdf" "$WORK/ark12.gbf" --name "Ark Pixel 12px" --ascent 13 --height 16
$M font import "$WORK/unifont.bdf" "$WORK/unifont.gbf" --name "Unifont 16"
# The 10px font has only about 1,000 Chinese characters: leave them all to
# Unifont, so that Chinese text is in one style.
$M font clear "$WORK/ark10.gbf" "$WORK/ark10.gbf" --range 3400-4DBF --range 4E00-9FFF --range F900-FAFF

for f in ark10:ark-pixel-10 ark12:ark-pixel-12 unifont:unifont; do
    python3 -c 'import sys, zlib; open(sys.argv[2], "wb").write(zlib.compress(open(sys.argv[1], "rb").read(), 9))' \
        "$WORK/${f%%:*}.gbf" "$OUT/${f#*:}.gbf.z"
done
ls -l "$OUT"/*.gbf.z
