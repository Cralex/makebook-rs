# The makebook GBA reader

This project's own reader for GBA books, freely licensed like the rest of
it. Books are built on it unless Makebook's `book.gba` is given with
`--template`. It is early work: see "Not yet" below.

## Using it

| Button | Reading | Cursor mode (R) |
|---|---|---|
| Up, Down | back or forward by the scroll setting | previous or next link |
| Left, Right | change the scroll setting: Line, Page, Chap, Vol | previous or next link |
| A | | follow the link |
| B | go back from a link | go back from a link |
| L | info bars on and off | |
| R | cursor mode on and off | cursor mode off |
| Start | bookmarks | bookmarks |
| Select | settings | settings |

Up and Down repeat while held. Chap and Vol appear only in books with
chapters (`~c`) or volumes (`~v`). The book shows its splash screens, then
its cover (title and author): any button moves on.

**Bookmarks** (Start) lists up to 20 places in the book, in order, each
with the start of its line and how far through the book it is. If the
book marks an index (`~i`, such as a table of contents), the first row
goes to it, as in Makebook's reader. The next row adds a bookmark where
you are. A goes to a bookmark (B in the text then comes
back), Select deletes it, and B or Start closes the list.

**Settings** (Select): colour scheme (ink, white on black, sepia, night),
info bars, the scroll setting, and whether to show the opening screens
(splash screens and cover) or go straight to the text. Up and Down choose,
Left and Right (or A) change, and B or Select closes.

The reader saves the position, bookmarks and settings in the cartridge's
SRAM about 1.5 seconds after they change, and takes them back when the same
book starts again. The save is 992 bytes at the start of SRAM: `MBR2`, a
hash of the book's line count and title, the top line, the settings, and
the bookmarks (each its line and the first 43 bytes of its text). Saves
from the first version (`MBR1`, 16 bytes) still load.

## Code

- `crates/reader-core`: everything that doesn't touch the hardware, in
  `no_std` Rust without allocation: the book's field table, text
  decompression, line drawing, and the screens and controls. It runs the
  same on a computer, where `makebook book preview` uses it and the tests
  check it reads every line of every reference book as the builder does.
- `crates/reader-gba`: start-up, the screen (mode 3), buttons and the save.
  Built with nightly Rust (`build-std`) for `thumbv4t-none-eabi`;
  `crates/reader-gba/build-rom.sh` builds it and installs the ROM as
  `crates/makebook/src/gba/reader.gba`, which the builder embeds. So only
  changing the reader needs nightly Rust and devkitPro (for `gbafix` and
  `objcopy`).

## The template

The reader ROM keeps Makebook's layout, so the builder treats both
templates alike: code and constant data below 0x10000, then the field table
at 0x10000 (title at 0x10100 and author at 0x10200, as in Makebook's
template), and the book data from 0x10400. It is marked by
`makebook-rs reader 1` at 0x10300. The fields the builder doesn't write
come from the reader's table: +0x08 line height (12), +0x2C and +0x30
the title and author pointers, +0x40 lines per lookup entry (16).

It reads the book data as described in [formats.md](formats.md), with
these additions:

- **Index.** +0x98 is the line marked `~i` + 1, or 0 if none. (Where
  Makebook keeps it isn't known; its template doesn't use +0x98, and its
  books rebuild byte for byte without it, so Makebook's books don't get
  the field.)
- **Splash screens.** +0x50 points to a table of +0x54 ROM pointers, one
  per splash screen, shown in order. Each record is u16 width, u16 height,
  u16 frames to show (0: until a button is pressed), u16 flags (bit 0: the
  pixels are compressed in the GBA BIOS's LZ77 format, type 0x10), then
  the BGR555 pixels, top row first. A screen smaller than 240×160 is
  centred on black. (In Makebook's template these fields point to its own
  startup screens, in a format of its own.)
- **JPEG pictures** are stored decoded, as BMP picture records (`01 w h`
  and BGR555 pixels), since the reader doesn't decode JPEG.
- **Combining glyphs** (bit 7 of the width byte, such as Hebrew points)
  are drawn at the pen without moving it. Right-to-left lines are stored
  reversed, so a point comes before its letter. (Still to compare with
  Makebook's reader.)

## Not yet

- Music: songs are left out of books built on this reader, with a warning.
- The GB reader.
- Fonts of its own: books still need a font, such as one from Makebook.
