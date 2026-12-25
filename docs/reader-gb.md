# The makebook GB reader

This project's own reader for Game Boy and Game Boy Color books, freely
licensed like the rest of it. `book build --gb` builds a GB book on it, in
the built-in fonts unless `--font` says otherwise; `--template book.gb`
builds on Makebook's reader instead. It is early work: see "Not yet"
below.

## Using it

| Button | |
|---|---|
| Up, Down | back or forward by the scroll setting |
| Left, Right | change the scroll setting: Line, Page, Chap, Vol |
| A | colour scheme: ink, white on black, sepia, night |
| B | the bar on and off |

Up and Down repeat while held. Chap and Vol appear only in books with
chapters (`~c`) or volumes (`~v`). The book opens on its cover (the title
and author rows, centred): any button moves on. The bar at the bottom shows
the scroll settings, the chosen one marked, and how far through the book
the bottom of the screen is. On the original Game Boy the schemes are
shades of grey.

The reader saves the position and settings in the cartridge's RAM about
1.5 seconds after they change, and takes them back when the same book
starts again: 16 bytes at the start of RAM, `MBG1`, the book's checksum
and line count, the top line, the scroll setting, scheme and bar.

## How it works

`crates/reader-gb/src/main.asm`, assembled with RGBDS
(`crates/reader-gb/build-rom.sh`, which installs the ROM as
`crates/makebook/src/gb/reader.gb` for the builder to embed). So only
changing the reader needs RGBDS.

The ROM is 32 KB (two banks), so a book's text starts at bank 2; it is
marked by `makebook-rs gb 1` at 0x160. Otherwise books use the format
Makebook's GB reader reads (see "GB book ROMs" in
[formats.md](formats.md)): the header fields at 0x150-0x15F, text banks
of sectors of lines, and a glyph bank.

The screen is a bitmap: 360 tiles, each used once. The background reaches
only 256 tiles at a time, so a LYC interrupt switches the tile data area at
line 72; the top half's tiles are at 0x8000-0x8B3F, the bottom half's at
0x8CC0-0x97FF (signed tiles −52 to 127), numbered down each column so a
column of pixels is a run of bytes. A page is drawn into a copy in WRAM,
one bit a pixel, then copied to VRAM a byte at a time while the LCD isn't
reading it (modes 0 and 1); only the first bitplane is used, so the
schemes are palettes of two colours. On a Game Boy Color the reader runs
at double speed.

A page takes about 0.2 seconds to appear on a Game Boy Color and 0.5 on
the original, most of it drawing the glyphs.

`tools/gb-shot` runs a ROM in an emulator (mizu-core), presses buttons and
saves the screen, for checking the reader without an emulator window:

```sh
cd tools/gb-shot && cargo run --release -- book.gb 'shot-#.png' --keys 'a/down/right,down'
```

## Not yet

- Bookmarks and a settings screen, as in the GBA reader.
- Faster drawing, and on the Game Boy Color, copying with HDMA into a
  second VRAM bank so a new page appears all at once.
- Comparing with Makebook's GB reader (its scroll-bar languages, header
  0x150, aren't used yet).
