# Makebook file formats

Notes from examining files made by Makebook 2.3b and 4.92b. Multi-byte values
are little-endian unless stated otherwise. "Unknown" means not yet decoded.

## Fonts (`.gbf`)

### Header (32 bytes, both versions)

| Offset | Size | v0 (2.x) | v1 (4.x) |
|---|---|---|---|
| 0 | 6 | `MBFONT` | `MBFONT` |
| 6 | 2 | version = 0 | version = 1 |
| 8 | 1 | fixed pitch (0 = proportional, 1–9 = width) | 0 in all known fonts |
| 9 | 1 | font type: 0 = Western, 1 = Korean | line height in pixels (6–16) |
| 10 | 4 | reserved, 0 | 0 in all known fonts |
| 14 | 2 | reserved, 0 | unknown; probably a mask of supported code pages (added in 4.3) |
| 16 | 16 | name, Latin-1, space-padded | same |

Values of bytes 14–15 in the 4.92b fonts: Tiny Sans `08 17`, Medium Sans
`2e bf`, Large Serif `2e ff`, Big5 `30 bf`, Verdana `00 04`.

### v1 glyphs

65,536 records of 33 bytes follow the header, one per UTF-16 code unit
(glyph *n* is the character U+*n*). The file is always 2,162,720 bytes.

| Offset | Size | Field |
|---|---|---|
| 0 | 1 | bits 0–6: advance width in pixels; bit 7: combining (non-spacing) mark |
| 1 | 32 | 16 rows, top first, each a **big-endian** 16-bit word; bit 15 is the leftmost pixel |

Only the first *height* rows are used. Combining glyphs (for example the
Hebrew points U+05B0–U+05C2) are drawn over the previous character without
moving the pen.

### v0 glyphs

9-byte records: a width byte, then 8 rows of one byte each (bit 7 leftmost).
A Western font has 224 records for codes 0x20–0xFF (2,048 bytes in total).
A Korean font has 2,446 records indexed through Makebook 2.x's Korean
`.gfd` table.

## Code page tables (`.gfd`)

Text files with CRLF line endings. Line 1 is a title (for example
`1252 - West European`). Each further line maps a code in the code page to a
Unicode code point, both in hex, followed by a comment after `;`:

    0021 0021	;Exclamation mark

These match the public Unicode Consortium mapping tables (CP1252.TXT,
JIS0208.TXT and others), so this project generates its own from Unicode data.
4.92b ships tables for code pages 874, 932, 936, 949, 950, 1250–1258, Shift
JIS, JIS X 0201/0208/0212, and a Unicode table (`gbfd0000.gfd`).

## GBA book ROMs

A book is the reader engine template (`book.gba`, 130,062 bytes in 4.92b)
with patches, followed by the book data, padded to a power-of-two size.

Patched in the template:

- `0xA0–0xAB`: game title (for example `BRFONTCHARS`); `0xBD` header checksum.
- `0x10000` onward: a table of 32-bit fields that the engine reads through
  the base address `0x08010000`. Pointers are GBA ROM addresses
  (`0x08000000` + file offset).

The template keeps fixed data in this area: `0x10100` title and `0x10200`
author line (length-prefixed strings), `0x10300` colour-scheme palettes
(BGR555), `0x10500` status-bar font tiles. The book data that Makebook adds
starts right after the template (offset `0x1FC10` in 4.92b).

Fields, from the two sample books and from which engine functions read
them (meanings marked ? are guesses still to confirm):

| Field | Template | Samples | Meaning |
|---|---|---|---|
| +0x04 | `4876` | varies | registration (see below) |
| +0x08 | `0c` | `0c` | ? |
| +0x0C | `14` | `15` | ? |
| +0x14 | `08010500` | same | status-bar font tiles |
| +0x18 | `08012d00` | same | ? fixed table in template |
| +0x20 | `0b` | `0b` | ? |
| +0x24 | `08010300` | same | colour palettes |
| +0x28 | in template | varies | pointer: start of glyph data? |
| +0x2C | `08010100` | same | title |
| +0x30 | `08010200` | same | author |
| +0x34 | pointer | varies | pointer: line table? |
| +0x38 | `2ae` | `0b`, `1e` | line count; read by most display code |
| +0x3C | pointer | varies | pointer: ? |
| +0x40 | `10` | `10` | ? |
| +0x44–0x4C | pointers | vary | pointers: ? |
| +0x50, +0x54 | `080100f0`, `3` | same | splash screen table and count? |
| +0x58, +0x5C | 0 | vary | ? |
| +0x60 | 0 | `0`, `1` | picture count (picTest has one picture) |
| +0x64 | 0 | end of data | ? |
| +0x68 | `080149da` | same | ? fixed table in template |
| +0x6C–0x78 | 0 | constants | registration (see below) |
| +0x7C, +0x80 | 0 | vary | offset table and base: entry *i* is `base + table[i]`, −1 = none (index marks?) |
| +0x84 | 0 | 0 | ? |
| +0x88 | 0 | 0 | ? |
| +0x90 | 0 | end of data | pointer to records starting with −1 or values (bookmarks/links?) |
| +0x94 | 0 | 0 | ? |
| +0xA0 | 0 | `Administrator` | user name (string) |

**Registration.** Fields +0x04 and +0x6C–0x78 carry Makebook's registration
status, which unlocks the "registered" features in this engine. This project
does not reproduce or document the registered values: it writes values that
the engine treats as unregistered, as the unregistered Makebook does. Tests
that compare against the sample books ignore these fields.

### Text

Lines are grouped into **blocks**. Field +0x44 points to 13-byte block
records, in line order:

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | first line number |
| 4 | 2 | number of lines |
| 6 | 4 | offset of the block's data from the text base (field +0x34) |
| 10 | 2 | stored size of the data |
| 12 | 1 | flags; bit 0 = compressed |

Field +0x3C points to a lookup table of one u32 per +0x40 (16) lines, giving
the first block to search for a line. The engine then walks forward from
that block.

A block's data (after decompression) is its lines one after another, each a
length byte followed by that many bytes. In a line:

- bytes 0x20–0x7E are the characters themselves;
- `80 nn` is glyph *nn* of the book's own glyph table (characters outside
  ASCII, such as the cp1252 apostrophe in `picTest`);
- `01 xx ...` is a command: `01 0D` starts a paragraph or blank line,
  `01 hh 03 pp pp ss` is strip *ss* of picture *pppp*, drawn *hh* pixels
  tall (`28` = 40 in picTest, `48` = 72 in The Child Thief; a picture is
  drawn as one strip per line). Other commands not decoded yet;
- `04 01 nn nn nn nn` starts a link to target *nnnnnnnn* (big-endian) and
  `04 00` ends it (markup `~g{name}` … `~/g`).

`01 xx` moves the pen to x = *xx* pixels. Makebook uses it for the
paragraph indent (`01 0D`, 13 px) and to centre pictures (`01 48` for a
96 px picture: (240 − 96) ÷ 2 = 72).

### Layout (how Makebook 4.92 wraps text)

Verified against about 39,600 lines of three books (default settings, 12 px
font):

- **Paragraphs.** In the source, a single newline is a space and two
  newlines end a paragraph. Each newline beyond two adds a blank line,
  stored as just the indent (`01 0D`). A paragraph's last line ends with a
  space.
- **Indent.** A paragraph's first line starts with `01 0D` (x = 13), except
  when the paragraph starts with `~v`, `~i` or `~c`.
- **Wrapping.** Greedy, word by word (a word ends at a space). A word stays
  on the line if the line would end at x ≤ 238 after it, measuring each
  glyph's full advance width; on a paragraph's indented first line the
  limit is 239. A space that doesn't fit is dropped, so a wrapped line
  ends either with a space or with the word that filled it.

### Text compression

Compressed blocks (Makebook 4.7 and later) use a Deflate-like scheme:
LZ77 matches coded with two Huffman trees over Deflate's alphabets (286
literal/length symbols, 30 distance symbols). Differences from Deflate:

1. **Header.** The block starts with 286 literal/length *frequencies* and
   then 30 distance frequencies, one byte each, run-length coded: a byte
   other than `FF` is one frequency; `FF FF` is 255; `FF n v` is *n* copies
   of *v*. The bit stream starts at the next byte.
2. **Trees** are built from the frequencies. Nodes are numbered: symbols
   first, then each new internal node in order. Each step scans all nodes
   with nonzero weight in index order, keeping a "lightest" and a "second":
   a node lighter than the lightest replaces it (the old lightest is *not*
   moved to second); otherwise a node lighter than the second replaces it.
   Ties keep the earlier node. If there is no second, the last node created
   is the root. Otherwise a new node gets the sum of the two weights, with
   the lightest as its 0 child and the second as its 1 child, and both are
   set to weight 0. A tree with no merges has the last symbol as its root
   and is never read (`fontchars` has no matches, so no distance codes).
3. **Bits** are read most significant first. Extra bits are read as one
   MSB-first number.
4. Symbol 256 ends the block. Length symbols 257–285 and distance symbols
   use Deflate's base and extra-bit tables, except that symbol 285 means
   length **259** (Deflate: 258).

**How Makebook compresses** (our encoder reproduces it byte for byte):

- LZ77 is greedy: at each position, take the longest match of at least
  5 bytes (up to 259) anywhere earlier in the block, preferring the
  earliest occurrence on ties; otherwise emit a literal.
- The end-of-block symbol is counted once. If there are no matches,
  distance symbol 0 still gets a frequency of 1.
- Frequency runs of 4 or more equal values (up to 254) are written as
  `FF n v`.
- The bit stream is padded with zero bits to a whole byte.

**Frequency scaling.** Makebook counts each symbol in the block, then
divides every count by (largest count ÷ 255) + 1, integer division, keeping
at least 1 for any symbol that occurs. Blocks hold at most 4,096 bytes of
decompressed text.

**Known Makebook 4.92b bug.** Its LZ77 match finder occasionally emits
matches that point at the wrong text, sometimes even before the start of the
block. The engine decodes these faithfully, so the reader shows garbled text
(and, for references before the block, whatever is in RAM there). Seen in 3
of the 1,124 blocks of a KJV Bible book, all in very repetitive passages
(census lists in Numbers). Our encoder must not reproduce this; our decoder
reports it as an error.

### Glyphs

Field +0x28 points to the book's glyph table: 33-byte records as in v1
fonts, starting at character 0x20. The engine uses bits 0–4 of the width
byte as the width (bit 7 = combining). Records 0x20–0x7F are ASCII; record
0x80 + *nn* is the glyph for `80 nn` in the text. Field +0x08 is the line
height (12 for Font_12).

### Links, volumes and pictures

- +0x48: link targets, one u32 line number per target, ended by −1
  (markup `~t{name}`).
- +0x4C: volume starts, u32 line numbers ended by −1 (markup `~v`; shown on
  the progress bar).
- +0x58/+0x5C/+0x60: picture table and count. A JPEG picture record is
  `02 ww hh` followed by the JPEG file unchanged (`~b{file.jpg}`).

- +0x64: all link-target lines in ascending order (−1 terminated is not
  used; the table ends where +0x7C begins).
- +0x7C: song offset table, one u32 per song, relative to +0x80.
- +0x80: song data. Each song is a standard MIDI file (`MThd` …) with a
  short prefix (one byte, `09` in the Harry Potter book; not decoded).
- +0x84: number of songs.
- +0x88: MIDI instrument table (696 bytes) and +0x8C: instrument samples
  (54,160 bytes); together these are Makebook's `midiinst.dat`, included
  only in books with songs.
- +0x90: records filled with `FF` (36 bytes in most books); probably
  default bookmark slots. Not decoded.

### Order of the book data

After the template, Makebook writes: line lookup table (+0x3C), block
records (+0x44), link targets (+0x48), volume starts (+0x4C), text
(+0x34), glyphs (+0x28), picture table (+0x58), picture data (+0x5C),
sorted targets (+0x64), song offsets (+0x7C), songs (+0x80), MIDI
instruments (+0x88) and samples (+0x8C), then the +0x90 records. Books made
with the "fix size" option are padded with `FF` to a power of two.

### Grouping and glyph numbering

- Lines go into blocks greedily: a block takes lines while its
  decompressed size (each line is 1 + length bytes) stays at or under
  4,096 bytes. (Checked against every block of 28 books.)
- Non-ASCII characters are numbered (`80 nn`) in order of first appearance
  in the book.

Not decoded yet: bitmap pictures, the song prefix, the +0x90 records,
and why a few blocks are stored uncompressed.

## GB book ROMs

Not examined yet for 4.92b. The 2.3b engine (`book.asm`) is a 64 KB MBC1 ROM
titled `GB CLASSICS`; the 4.92b template is 128 KB with MBC1 + RAM.

## Markup

Text can contain tags, for example `~b{picture.bmp}` to insert a picture.
The full tag set is described in Makebook's help file; to be documented here.
