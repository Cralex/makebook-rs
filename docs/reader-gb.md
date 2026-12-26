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
shades of grey. As in Makebook's reader, the text starts a pixel in from
the left edge of the screen.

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

The screen is a bitmap: 360 tiles, each used once, numbered down each
column so a column of pixels is a run of rows. A page is drawn into a copy
in WRAM laid out as tiles are, two bytes a row: bitplane 0 holds the top
half of the screen, bitplane 1 the bottom half. Only two colours are used,
so the schemes are palettes of two.

- **Game Boy Color.** The copy is used as it is: 180 tiles, each shown
  twice, in the top half with a palette that shows plane 0 and in the bottom
  half with one that shows plane 1 (the map's attributes choose). That
  leaves room in VRAM for two screens (tiles 0-179 with the map at 0x9800,
  tiles 180-359 with the map at 0x9C00). A page is copied by HDMA to the
  screen not shown, which is then shown from the next frame, so it appears
  all at once. The reader runs at double speed.
- **Original Game Boy.** The background reaches only 256 tiles at a time,
  so a LYC interrupt switches the tile data area at line 72: the top half's
  tiles are at 0x8000-0x8B3F, the bottom half's at 0x8CC0-0x97FF (signed
  tiles −52 to 127). Plane 0 of each is copied from the copy, a tile (8
  rows) at the start of each HBlank: that takes at most 63 M-cycles of the
  71 before the next line's mode 3.

Glyphs are drawn a part at a time. A glyph's row is two bytes, and at a pen
position of 8 × column + shift each byte goes into two columns: shifted
right into its own, and the bits shifted out into the next. The shifts come
from tables (16 pages, made by the assembler), and each part is drawn down
the glyph's rows by unrolled code. At the start the reader notes each
glyph's extent (its rows with pixels, and its bytes ORed down the rows), so
blank rows and parts are skipped.

While you read, the reader draws ahead the screen Down would show, or the
text's first screen while the cover is shown. On a Game Boy Color it goes
to the screen not shown, on the original Game Boy to a second copy in WRAM.
If the next screen asked for is that one, it is only shown, or copied. The
keys are read in the vertical blank interrupt and queued, so no press is
lost while a page is drawn; drawing ahead stops for any key but Down.

A page turn takes about 3 frames (0.05 seconds) on a Game Boy Color and 4
on the original Game Boy when it was drawn ahead; otherwise, as after Up or
when keys come faster than pages can be drawn ahead, a full page of text
takes about 9 frames (0.15 seconds) on a Game Boy Color and 15 (0.25
seconds) on the original Game Boy. Of that, drawing the glyphs is about
half.

`tools/gb-shot` runs a ROM in an emulator (mizu-core), presses buttons and
saves the screen, for checking the reader without an emulator window:

```sh
cd tools/gb-shot && cargo run --release -- book.gb 'shot-#.png' --keys 'a/down/right,down'
cd tools/gb-shot && cargo run --release -- book.gb out.png --keys a,down --time down
```

The second prints how many frames a page turn takes: from pressing Down to
the last frame that changed the screen.

## Not yet

- Bookmarks and a settings screen, as in the GBA reader.
- Faster drawing when the page wasn't drawn ahead: lines are decoded and
  glyphs set up one at a time.
- Comparing with Makebook's GB reader (its scroll-bar languages, header
  0x150, aren't used yet).
