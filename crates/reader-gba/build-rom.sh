#!/bin/sh
# Build the reader and install it as the builder's built-in template
# (crates/makebook/src/gba/reader.gba). Needs the nightly toolchain with
# rust-src (rustup installs it from rust-toolchain.toml), and devkitPro's
# gbafix and objcopy (DEVKITPRO, default /opt/devkitpro).
set -e
cd "$(dirname "$0")"
DEVKITPRO=${DEVKITPRO:-/opt/devkitpro}
cargo build --release
out=../makebook/src/gba/reader.gba
"$DEVKITPRO/devkitARM/bin/arm-none-eabi-objcopy" -O binary target/thumbv4t-none-eabi/release/makebook-reader-gba "$out"
"$DEVKITPRO/tools/bin/gbafix" "$out" -tMAKEBOOK -cMKBK -m00 >/dev/null
echo "$out: $(wc -c < "$out" | tr -d ' ') bytes"
