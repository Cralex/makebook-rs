#!/bin/sh
# Assemble the GB reader and install it as the builder's built-in GB
# template (crates/makebook/src/gb/reader.gb). Needs RGBDS 1.0 or later
# (rgbasm, rgblink, rgbfix).
set -e
cd "$(dirname "$0")"
mkdir -p build
rgbasm -Wall -o build/main.o src/main.asm
rgblink -p 0 -m build/reader.map -n build/reader.sym -o build/reader.gb build/main.o
# CGB-compatible ($80), MBC5 + RAM + battery, 2 KB RAM, padded to 32 KB.
rgbfix -v -c -m 0x1B -r 0x01 -t MAKEBOOK -p 0 build/reader.gb
out=../makebook/src/gb/reader.gb
mkdir -p "$(dirname "$out")"
cp build/reader.gb "$out"
echo "$out: $(wc -c < "$out" | tr -d ' ') bytes"
