# The makebook GBA reader

This project's own reader for GBA books, freely licensed like the rest of
it. Books are built on it unless Makebook's `book.gba` is given with
`--template`. It reads everything a Makebook 4.92 book can hold; see "Not
yet" below for what is still to come.

## Using it

| Button | Reading | Cursor mode (R) |
|---|---|---|
| Up, Down | back or forward by the scroll setting | previous or next link |
| Left, Right | change the scroll setting: Line, Page, Chap, Vol | previous or next link |
| A | | follow the link |
| B | go back from a link | go back from a link, or if there is none, cursor mode off |
| L | info bars on and off | |
| R | cursor mode on and off | cursor mode off |
| Start | bookmarks | bookmarks |
| Select | settings | settings |

Up and Down repeat while held. Chap and Vol appear only in books with
chapters (`~c`) or volumes (`~v`). The book shows its splash screens, then
its cover (title and author): any button moves on. As in Makebook's
reader, the text starts a pixel in from the left edge of the screen
(pictures are where the book puts them).

**Bookmarks** (Start) lists up to 20 places in the book, in order, each
with the start of its line and how far through the book it is. If the
book marks an index (`~i`, such as a table of contents), the first row
goes to it, as in Makebook's reader. The next row adds a bookmark where
you are. A goes to a bookmark (B in the text then comes
back), Select deletes it, and B or Start closes the list.

**Settings** (Select): colour scheme (ink, white on black, sepia, night),
info bars, the scroll setting, whether to show the opening screens
(splash screens and cover) or go straight to the text, and in books with
songs the music's loudness (loud, normal, quiet or off). Up and Down choose,
Left and Right (or A) change, and B or Select closes.

**Music.** The splash screens' song (`~ms`) starts with the first splash
screen and the cover's (`~mc`) with the cover; each plays once, on into
the text until the text has music of its own. Background music (`~mt`)
follows the top line on screen: the last `~mt` at or before it plays, over
and over, until a later one changes it or `~mt{}` stops it. Turning pages
within it doesn't start it again. A play link (`~p`) plays its song once
over the background, which starts again when it ends; following the link
again while its song plays stops it.

The reader saves the position, bookmarks and settings in the cartridge's
SRAM about 1.5 seconds after they change, and takes them back when the same
book starts again. The save is 992 bytes at the start of SRAM: `MBR2`, a
hash of the book's line count and title, the top line, the settings, and
the bookmarks (each its line and the first 43 bytes of its text). Saves
from the first version (`MBR1`, 16 bytes) still load.

## The music player

Like Makebook's reader (as its author described it), the player steps
through a song once a frame, 60 times a second (the builder has retimed
the song to a tick a frame), and has 8 voices: when all are busy, a new
note takes the place of a fading one, or else of the oldest. It mixes them
at 18,157 Hz, 304 samples a frame, into direct sound channel A. The mixing
is done in the vertical blank interrupt, so the music keeps time while a
page or picture is drawn, and runs as ARM code from internal RAM.

The instruments are its own rather than Makebook's samples: one for each
family of 8 General MIDI programs (piano, chromatic percussion, organ,
guitar, bass, strings, ensemble, brass, reed, pipe, synth lead, synth pad,
synth effects, ethnic, percussive and sound effects), each a single-cycle
wave made from a few harmonics and a loudness envelope. Drums are a
falling sine (bass drums and toms), noise of different lengths (snares,
hi-hats, cymbals) or a square wave (cowbell). Channel volume, pitch bend
and the pitch-bend range are followed; other controllers are ignored.
The waves are computed when the reader is built
(`crates/reader-core/build.rs`), and `makebook song render` plays a MIDI
file through the same code into a WAV file.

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
`makebook-rs reader 2` at 0x10300 (the digit is its version: 2 added
glyphs past 256). The fields the builder doesn't write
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
- **Songs** are stored as in Makebook's books (+0x7C to +0x84, and the
  +0x90 music records), but without Makebook's instrument table and
  samples: +0x88 and +0x8C are 0.
- **The save** has one more setting: byte 17 is the music volume + 1 (0 in
  saves from before music, read as normal).

## Not yet

- Comparing the music with Makebook's reader: how its songs end, loop and
  give way to each other is this reader's own choice.
