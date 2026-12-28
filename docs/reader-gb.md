# The makebook GB reader

This project's own reader for Game Boy and Game Boy Color books, freely
licensed like the rest of it. `book build --gb` builds a GB book on it, in
the built-in fonts unless `--font` says otherwise (Pocket 8, 16 lines a
screen, when it has every letter of the text); `--template book.gb`
builds on Makebook's reader instead. It is early work: see "Not yet"
below.

## Using it

| Button | |
|---|---|
| Up, Down | back or forward by the scroll setting |
| Left, Right | change the scroll setting: Line, Page, Chap, Vol |
| A | choose a link (then Up, Down, Left, Right move, A follows, B stops) |
| B | go back from a link, bookmark or the index |
| Start | bookmarks |
| Select | settings |

Up and Down repeat while held. Chap and Vol appear only in books with
chapters (`~c`) or volumes (`~v`). The book shows its splash screens
(`--splash`: pictures of up to 160×144, centred on black, in four greys),
each until a button or for `--splash-seconds`, then its cover (the title
and author rows, centred): any button moves on. The bar at the bottom shows
the scroll settings, the chosen one marked, and how far through the book
the bottom of the screen is. Its labels follow `--scroll-language` (in
Finnish, German, Russian, Korean, icons and the rest of Makebook's list),
or `--scroll-labels` gives your own four, such as `Ligne,Page,Chap.,Vol.`.
On the original Game Boy the schemes are
shades of grey. As in Makebook's reader, the text starts a pixel in from
the left edge of the screen.

**Links** (`~g{name}...~/g` to a `~t{name}`) are underlined. A starts
choosing one, the first on screen shown light on dark; Down and Right
choose the next, Up and Left the one before, scrolling a line past the
last or first. A follows it and B stops choosing. While choosing, the
bar (if shown) says "Links: A follow, B back", as on the GBA reader. B in the text goes back
to where you followed a link, bookmark or the index from (up to 8 places).
A link's part on each line counts as one, as on the GBA reader. GB books
have no music, so play links (`~p`) are plain text.

**Bookmarks** (Start) lists up to 20 places in the book, in order, each
with the start of its line and how far through the book it is. If the
book marks an index (`~i`, such as a table of contents), a row goes to it;
the next row adds a bookmark where you are. A goes to a bookmark (B in
the text then comes back), Select deletes it, and B or Start closes the
list.

**Settings** (Select): colour scheme, the bar, the scroll setting, and
whether to show the opening screens (splash screens and cover) or go
straight to the text. Up and Down
choose, Left and Right (or A) change, and B or Select closes.

The reader saves the position and settings in the cartridge's RAM about
1.5 seconds after they change, and bookmarks as soon as they change, and
takes them back when the same book starts again. The save is at the start
of RAM: 16 bytes of `MBG2`, the book's checksum and line count, the top
line, the scroll setting, scheme, bar and whether to skip the opening
screens; then
the number of bookmarks (at 0x10), and from 0x20 the bookmarks, 32 bytes
each: the line, its percentage, and the start of its text (a length and up
to 26 bytes of the stored line). Saves from the first version (`MBG1`,
without bookmarks) still load.

## How it works

`crates/reader-gb/src/main.asm`, assembled with RGBDS
(`crates/reader-gb/build-rom.sh`, which installs the ROM as
`crates/makebook/src/gb/reader.gb` for the builder to embed). So only
changing the reader needs RGBDS.

The ROM is 32 KB (two banks), so a book's text starts at bank 2; it is
marked by `makebook-rs gb 4` at 0x160 (the digit is the reader's version:
links came with 2, pictures of its own with 3, 4,096 glyphs with 4). The builder writes fields
of ours after it: the index line (`~i`) + 1, or 0, at 0x170 (u32 LE); the first
splash screen's bank (u16 LE) at 0x174 and how many there are at 0x176;
the link table's first bank and the number of links (u16 LE each) at
0x178; the pictures' directory bank and how many pictures (u16 LE each)
at 0x17C; and from 0x180 the scroll bar's four labels, each a length and its bytes as in a
line, or a 0 for the reader's English. The labels' characters are glyphs
of the book like any other, taken from the fallback fonts (Unifont) when
the book's font lacks them; a fallback glyph that would lose rows on the
font's baseline (16-pixel CJK in a 10-pixel font) is kept whole, at the
top, as the bar has room for it. Otherwise books use the format
Makebook's GB reader reads (see "GB book ROMs" in
[formats.md](formats.md)): the header fields at 0x150-0x15F, and text
banks of sectors of lines; but the glyphs are kept as below.

A book has up to 4,096 glyphs beyond ASCII, not Makebook's 256: in a line,
`8p nn` (p from 0 to F) is glyph 256 × p + nn, so `80 nn` is as before.
The glyphs are in pages of 256, a bank each, from the glyph bank (header
0x155): page 0 holds ASCII (glyph *c* for character *c*), page p + 1 the
glyphs of `8p nn`. In a page's bank, glyph *g* has its 16 rows (two bytes
each) at 0x4000 + 32 × *g*, and one byte in each of five tables: how far
it moves the pen (0 if combining) at 0x6000 + *g*; then, over the rows the
reader draws (the line height, at most 16), how many rows from the first
with pixels to the last (0 if none) at 0x6100 + *g*, the first at
0x6200 + *g*, and its left and right bytes ORed down those rows at
0x6300 + *g* and 0x6400 + *g*. The builder works these out, so the
reader keeps nothing of them in RAM, and finds them with one bank switch
(only when the page changes) and a byte load each. The pages' banks are
in a row, none a multiple of 0x20. (Before version 4: Makebook's glyph
banks, and 256 glyphs.)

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
  tiles −52 to 127). Each tile has two planes, so there are two screens
  here too: a page is copied into the plane not shown, a tile (8 rows) at
  the start of each HBlank (at most 63 M-cycles of the 71 before the next
  line's mode 3), and that plane is shown from the next frame by changing
  the palette (showing plane 0, colours 0 and 2 are paper and 1 and 3 ink;
  showing plane 1, colours 0 and 1 are paper). The bookmarks and settings
  are copied straight onto the plane shown, which is quicker, as nothing is
  drawn ahead for them.

Glyphs are drawn a part at a time. A glyph's row is two bytes, and at a pen
position of 8 × column + shift each byte goes into two columns: shifted
right into its own, and the bits shifted out into the next. The shifts come
from tables (16 pages, made by the assembler), and each part is drawn down
the glyph's rows by unrolled code. The glyph's extent (its rows with
pixels, and its bytes ORed down the rows), stored with it, lets blank rows
and parts be skipped. A glyph's rows are drawn down to the line
height (at most 16), as the GBA reader does. Most glyphs take a shorter
path: when all of a line is in one half of the screen, the line's place is
worked out once, and a glyph whose pixels are in its left byte, and whose
column bytes don't cross a 256-byte page, is ORed in by a
loop that steps 8-bit registers.

A line is found by halving over the text banks (each starts with a sector
record that gives its first line), then walking that bank's few sectors, so
it takes as long anywhere in a book.

While you read, the reader draws ahead the screen Down would show (or the
text's first screen while the cover is shown) on the screen not shown, and
then the screen Up would show into a second copy in WRAM. If the next
screen asked for is the first, it is only shown; if it is the second, it
is copied to the screen not shown, which is then shown. The keys are read
in the vertical blank interrupt and queued, so no press is lost while a
page is drawn; drawing ahead stops for any key but the one it is drawing
for.

A page drawn ahead takes about 3 frames (0.05 seconds) to show after Down
on either Game Boy, and 4 (Game Boy Color) or 5 (original Game Boy) after
Up. Otherwise, as after a jump or when keys come faster than pages can be
drawn ahead, a full page of text takes about 6 frames (0.1 seconds) on a
Game Boy Color and 12 (0.2 seconds) on the original Game Boy, wherever it
is in the book. Most of that is setting up and drawing the glyphs.

Splash screens are kept two to a bank after the glyphs, each 16 bytes (its
frames to show, u16 LE, 0 to wait for a button) and then the screen's 360
tiles at two bits a pixel, in the order the reader's map uses: the top
half's 180 column by column, then the bottom half's. The reader loads one
with the LCD off, so it appears all at once: on the original Game Boy into
the text's tiles (both planes) with four greys, on a Game Boy Color the
top half's tiles to VRAM bank 0 and the bottom half's to bank 1, with a
palette of greys. Afterwards it sets VRAM up for the text again. While the
LCD is off there are no vertical blanks, so a timer interrupt (about 64
times a second) reads the keys then.

Pictures (`~b{file}`) can be PNG, JPEG or BMP files of any size; a
picture wider than the screen is made 160 pixels wide. Each is turned into
ink and paper: a 1-bit BMP as Makebook takes it (a 1 bit is ink, whatever
its palette), anything else made grey and dithered (Floyd–Steinberg), so
greys come out as patterns of dots. Ink takes the colour scheme's ink, as
text does. A picture is centred and takes a line of the text for each
line height of it, `03`, its number (u16 LE) and which line of it; so it
scrolls with the text, is drawn ahead with it, and isn't limited by the
256 glyphs. A bookmark on one shows "Picture".

The builder keeps a picture by screen column, already placed: for each
column it covers, its bytes from the top. The reader ORs a line's rows of
each column straight into the page's copy, with no shifting. After the
link table comes a directory bank, 8 bytes a picture (its bank and address
there, u16 LE each; its first column; how many columns; its height, u16
LE), then the pictures packed into banks. A picture taller than a bank's
worth is kept in parts, each numbered as a picture. (On Makebook's reader,
and on this one before version 3, a GB picture must be a 1-bit BMP 160
wide, cut into glyphs as Makebook does: see formats.md.)

Links are marked in the lines as on the GBA (`04 01` and the link's
number, big-endian, then `04 00` at its end; a link that runs on to the
next line starts again there). The link table follows the glyphs and
splash screens, 4096 targets (u32 LE lines, 0xFFFFFFFF for a missing
target) to a bank. While a page is drawn, each link's part is underlined,
counted, and the chosen one noted, so it is inverted once the lines are
drawn.

The bookmarks and settings screens are drawn into the same copy. Bookmarks
are kept in the cartridge's RAM (WRAM has no room for them) and read from
there a row at a time. Moving the chosen row between bookmarks only
inverts the two rows.

`tools/gb-shot` runs a ROM in an emulator (mizu-core), presses buttons and
saves the screen, for checking the reader without an emulator window:

```sh
cd tools/gb-shot && cargo run --release -- book.gb 'shot-#.png' --keys 'a/down/right,down'
cd tools/gb-shot && cargo run --release -- book.gb out.png --keys a,down --time down
```

The second prints how many frames a page turn takes: from pressing Down to
the last frame that changed the screen. `--sav save.sav` keeps the
cartridge's RAM between runs, for checking what the reader saves.

## Not yet

- Faster drawing still when the page wasn't drawn ahead: each glyph is set
  up on its own, which costs more than drawing its rows.
- Checking the scroll bar's words with speakers of each language (they
  are short forms of Line, Page, Chapter and Volume).
