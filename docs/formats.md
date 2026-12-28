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

- `0xA0–0xB1`: game title, 18 bytes padded with spaces (for example
  `BRFONTCHARS`); `0xBD` header checksum, −(sum of `0xA0–0xBC`) − 0x19.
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
| +0x08 | `0c` | `0c` | line height: font height + font header byte 10 |
| +0x0C | `14` | `15` | ? (Makebook always writes 0x15) |
| +0x10 | `00` | `00` | scroll-bar language (as GB header 0x150) |
| +0x14 | `08010500` | same | status-bar font tiles |
| +0x18 | `08012d00` | same | ? fixed table in template |
| +0x20 | `0b` | `0b` | ? |
| +0x24 | `08010300` | same | colour palettes |
| +0x28 | in template | varies | glyph table |
| +0x2C | `08010100` | same | title |
| +0x30 | `08010200` | same | author |
| +0x34 | pointer | varies | text base (block data) |
| +0x38 | `2ae` | `0b`, `1e` | line count; read by most display code |
| +0x3C | pointer | varies | line lookup table |
| +0x40 | `10` | `10` | lines per lookup entry |
| +0x44 | pointer | varies | block records |
| +0x48 | pointer | varies | `~c` lines |
| +0x4C | pointer | varies | volume starts |
| +0x50, +0x54 | `080100f0`, `3` | same | splash screen table and count? |
| +0x58, +0x5C | 0 | vary | picture offsets and picture data |
| +0x60 | 0 | `0`, `1` | picture count |
| +0x64 | 0 | varies | link table |
| +0x68 | `080149da` | same | ? fixed table in template |
| +0x6C–0x78 | 0 | constants | registration (see below) |
| +0x7C, +0x80 | 0 | vary | song offsets and song data |
| +0x84 | 0 | 0 | song count |
| +0x88, +0x8C | 0 | 0 | MIDI instruments and samples (books with songs) |
| +0x90 | 0 | end of data | music records |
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

The records end with a sentinel: `FF FF FF FF` and nine zero bytes. Makebook
stores a block uncompressed (flags 0) when compressing it doesn't make it
smaller, which happens only for very short blocks, such as a book's last.

Field +0x3C points to a lookup table of one u32 per +0x40 (16) lines, giving
the first block to search for a line. The engine then walks forward from
that block. Entry *i* is the block holding line 16·*i*, except that Makebook
stays on the previous block when that block ends exactly at line 16·*i*.
There are (lines + 15) ÷ 16 entries.

A block's data (after decompression) is its lines one after another, each a
length byte followed by that many bytes. In a line:

- bytes 0x20–0x7E are the characters themselves;
- `80 nn` is glyph *nn* of the book's own glyph table (characters outside
  ASCII, such as the cp1252 apostrophe in `picTest`). Makebook's readers
  take 256 of them; this project's readers also take `81 nn` to `8F nn`,
  glyph 256 × (*p* & 0xF) + *nn* for `8p nn`, up to 4,096;
- `01 xx` moves the pen to x = *xx* pixels. Makebook uses it for the
  paragraph indent (`01 0D`, 13 px) and to centre pictures (`01 48` for a
  96 px wide picture: (240 − 96) ÷ 2 = 72);
- `03 pp pp ss` draws strip *ss* of picture *pppp* (little-endian). A
  picture takes one line per strip (height ÷ line height, rounded up), each
  line `01 xx 03 pp pp ss`;
- `04 01 nn nn nn nn` starts link *nnnnnnnn* (big-endian) and `04 00` ends
  it (markup `~g{name}` … `~/g`). Links are numbered by name, in order of
  first appearance.
- `04 02 nn nn nn nn` starts a link that plays song *nnnnnnnn* (big-endian),
  ended by `04 00` (markup `~p{file}` … `~/p`). Like a link, one that wraps
  starts again at the beginning of the next line.

### Layout (how Makebook 4.92 wraps text)

Verified by rebuilding 27 GBA books byte for byte (default settings, 12 px
font); every other GBA book in the corpus differs for a known reason (an
edited source or the compressor bug below).

- **Paragraphs.** In the source, a single newline is a space and two
  newlines end a paragraph (Makebook also has a one-newline option). Each
  newline beyond that adds a blank line, stored as just the indent
  (`01 0D`). Runs of spaces count as one, and spaces at the start of a
  paragraph are dropped. A paragraph with no text makes no line.
- **Closing space.** Every word is followed by a space, if it fits (see
  below): so a paragraph's last line ends with a space, placed after the
  last character but before codes such as a link end (`… [>] 04 00`). The
  end of the file ends the last paragraph the same way.
- **Indent.** A paragraph's first line starts with `01 0D` (x = 13), except
  when the paragraph starts with `~v`, `~i` or `~c`.
- **Wrapping.** Greedy, word by word. A word stays on the line if the line
  would end at x ≤ 238 after it (the space before it included), measuring
  each glyph's full advance width; on a paragraph's indented first line the
  limit is 239. A line holding only the indent counts as started, so a
  word too long for the rest of it leaves an indent-only line behind; at
  x = 0 a word always stays. A space is kept only if the line still ends at
  x ≤ the limit with it, so a wrapped line ends with a space or with the
  word that filled it. Within a wrapped link, the link-start code is
  repeated at the start of each continuation line.
- **Long words.** Makebook's word reader (`GetWord`; 4.92b's at 0x4179fa)
  cuts a word while measuring it, whatever the line position. It takes a
  character while (width so far, counting the character) + (the
  character's width again) < screen width − 1 (239). Once the width so far
  reaches screen width − 10 (230), it takes the character and, if another
  character of the word follows, a hyphen. It then counts the hyphen's
  width in place of the next character's. At the end, the reader takes
  off the width of the character that stopped it, as it always does, even
  though in this case that width was never added. The pieces are then laid
  out as separate words. (2.3b's `GetWord` counted the next character in
  place of the hyphen; the result differs only when the two widths do.)
  A character taken this way is stored as its low byte, sign-extended: ”
  (U+201D) becomes U+001D, a glyph of its own, and U+0080–U+00FF would
  become U+FF80–U+FFFF.
- **Pictures** (`~b{file}`). A picture starts on a new line, ending the
  line before it if that has text (spaces alone make no line). After a
  picture, the rest of the paragraph starts a new, unindented line. If the
  paragraph then ends with newlines, that last line is written even if
  empty; at the end of the file, an empty last line is not written.
  Makebook loads a GBA book's pictures while it reads the text. If one
  can't be loaded (for example, a missing file), it reads that `~b{...}` as
  a newline, after an error message. The same goes for CJK text.
  Our builder does this too, with a warning.
- **`~v`, `~i`, `~c` inside a paragraph.** At the start of a paragraph they
  are markers. Elsewhere they first end the line (as a paragraph end would,
  with a closing space, if the line has text), and the rest of the
  paragraph continues on a new, unindented line, where the marker then
  applies (a volume or `~c` line is recorded there). The exception is `~v`
  in the middle of a source line (`Finn~v`): it is not a volume, but a
  character drawn with the space's bitmap, numbered as a glyph (`80 nn`).

### Right-to-left text (code pages 1255 and 1256)

When Makebook opens a text file it asks for the text's language and code
page. For Hebrew (1255) and Arabic (1256) it lays text out with a second
routine (4.92b: 0x4151d0; 0x414470 is the left-to-right one, 0x416160 the
CJK one). Verified by rebuilding Hebrew and Arabic test books, GB and GBA,
byte for byte.

- **Wrapping** is the same as left to right: same limits, same long-word
  cuts, same closing space.
- **Order.** Each line's characters and codes are stored in reverse, a code
  (such as a link start) staying whole. There is no bidirectional
  algorithm: Latin words and digits are reversed too, and brackets are not
  mirrored.
- **Position.** Every line starts with `01 x`, x = screen width − the
  line's width, counted from 1 (or from the indent, on a paragraph's
  indented first line). If the line's closing space didn't fit, Makebook
  counts the line as full: x = 1. A blank line that would be just the
  indent is `01 (W − indent)`.
- **Link ends.** A link end right after a word's last character moves past
  the space that follows the word.
- **Glyphs** are numbered in the order they are stored, as always.
  Combining glyphs (such as Hebrew points) count as no width.
- The title and author rows are not reversed.

Arabic text (1256) is also shaped, a piece at a time: Makebook cuts a word
first (as above), then shapes each piece, and counts its width again from
the shaped glyphs. Its table (4.92b: 0x4688a0, 16 bytes for each of
U+0621–U+06D3) gives each letter a joining type (dual, right, transparent,
none), two flags (joins the letter before, joins the letter after) and its
isolated, final, initial and medial forms.

- A dual-joining letter takes its medial form if the letter before it
  joins forward and the letter after it joins back; final if only the one
  before does; initial if only the one after does. A right-joining letter
  takes its final form if the letter before joins forward. Vowel marks
  (U+064B–U+0655) are skipped when finding a letter's neighbours.
- An unjoined letter keeps its base code; the isolated forms are not used.
- Then a lam in initial or medial form (U+FEDF, U+FEE0) followed by an alef
  in final form (U+FE82, FE84, FE88, FE8E), skipping vowel marks, becomes a
  lam-alef ligature (U+FEF5–U+FEFC); marks between them stay after it.
- Quirks: alef maksura (U+0649) is dual-joining, with initial and medial
  forms U+FBE8 and U+FBE9, which Makebook's fonts leave blank. The table's
  rows for U+06D2 (in code page 1256) and U+06D3 run into the ligature table
  that follows it, so those letters are never reshaped but count as joining
  on both sides. The rows for U+0677 and U+06B8 give U+0001 as some forms.

### CJK text (code pages 932, 936, 949 and 950)

Japanese, Chinese and Korean text has a layout of its own (4.92b:
0x416160), verified by rebuilding test books in all four code pages, GB
and GBA, byte for byte.

- **Reading.** Every byte of 0x80 or more starts a two-byte code, looked up
  in Makebook's table (Windows' mapping, with user-defined areas in the
  Private Use Area); a code the table lacks is U+0000. So in 932 the
  half-width katakana, single bytes there, are read in pairs, and a pair
  can swallow the first byte of the next character. A lead byte at the end
  of the file is dropped.
- **Indent.** Makebook's open dialog sets the indent from the font then
  selected: 2 × height + 2 for Chinese (936, 950), 12 otherwise; the book
  gets that plus 1 (27 or 13 with a 12 px font).
- **Lines** are filled a character at a time: there are no words, any
  character (Latin letters included) can end a line, and no hyphen is
  added. A line's width starts at 1 (or at the indent) and a character
  goes on it if the width stays below screen width − 1.
- **Spaces.** A run of spaces (ASCII or U+3000) is one ideographic space,
  U+3000. Korean (949) keeps every space as it is. Either way a space goes
  on the line whatever the width, so it can run past the edge.
- **Line-break rules.** When a character doesn't fit, Makebook first moves
  the line's last character down to the next line if it may not end a
  line (‘ “ 〈 《 「 『 【 〔 （ ［ ｛). Then, if the character that didn't
  fit may not start a line, it moves the character now last down too.
  Characters that may not start a line: ’ ” 、 。 〉 》 」 』 】 〕, the
  small kana ぁぃぅぇぉっゃゅょゎ ァィゥェォッャュョヮヵヶ, and ！ ） ， ． ： ；
  ？ ］ ｝. Moved characters go to the next line in the order they were
  moved (so two come out swapped).
- **Newlines.** One newline is nothing (no space). Two end a paragraph;
  each further newline adds an empty line (not an indent-only one). With
  one newline a paragraph, every newline ends one, so each further
  newline is an empty paragraph: a line with only the indent. There is no
  closing space.
- **Markers and pictures** (`~v`, `~c`, `~i`, `~b`) and the end of the text
  first end the line if it has anything on it, the indent included: so
  `~c` at a paragraph's start leaves the indent alone on a line, and the
  heading goes on the next, unindented line. The marker applies to that
  next line.
- **Pictures in GB books** don't work in Makebook 4.92b's CJK path. It
  writes none of the picture's tiles, so the paragraph's text runs on past
  it. Some paragraphs then end with as many empty lines as the picture has
  rows. A picture that can't be used leaves nothing. After the build,
  Makebook stops responding and has to be closed, leaving a copy of the
  template as a `.tmp` file. We don't reproduce this. Our builder lays
  out the picture's tiles as on the left-to-right path.
- **Links** are written as on the left-to-right path, but a link that
  wraps doesn't repeat its start code on the next line.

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

**Known Makebook 4.92b bugs.** Some of its blocks can't be read back.

- **Symbols left out of the tree.** In the tree builder above, a merged
  node that becomes the lightest doesn't demote the old lightest to second,
  so a symbol the block uses can be left out of the tree. Makebook writes
  it anyway, with a code of no bits (and then its extra bits), and the
  engine decodes the rest of the block out of step. Example: distance
  frequencies {8: 4, 10: 1, 12: 1}. 10 and 12 merge into a node of weight
  2, which becomes the lightest; 8 is never merged. This needs a small
  block with few matches. In the corpus it happens in 9 of 8,932 blocks:
  all 7 picture tests in "NOT working" (a few pictures in a row make very
  repetitive lines, `01 xx 03 pp pp ss`); a small Japanese test book; and a
  font sample that has no matches, so it does no harm there.
- **Three blocks of a KJV Bible book** (of 1,124), all in very repetitive
  passages (census lists in Numbers), are garbled some way into the block.
  They then refer to text before the block's start. Their trees are
  complete, so the cause is something else, probably the match finder.
  One other block of that book decodes, but Makebook's matches differ from
  ours.

The engine decodes all of these as written, so the reader shows garbled
text, and for references before the block, whatever is in RAM there. Our
encoder checks that each block decodes to its text. If it doesn't, the
block is stored uncompressed (flags 0) instead. Our decoder reports a match
before the block's start as an error.

**"Compress text" unchecked** (our `--no-compress`): every block is stored
uncompressed, with flags 0. The blocks are cut as for compressed text.

### Glyphs

Field +0x28 points to the book's glyph table: 33-byte records as in v1
fonts, starting at character 0x20. The engine uses bits 0–4 of the width
byte as the width (bit 7 = combining). Records 0x20–0x7F are ASCII; record
0x80 + *nn* is the glyph for `80 nn` in the text. Field +0x08 is the line
height (12 for Font_12).

### Links, volumes and pictures

- +0x48: the line of every `~c`, in text order, ended by −1. (Probably the
  reader's chapter list; it coincides with the link targets in books whose
  chapter headings are `~cChapter 1~t{chap1}`.)
- +0x4C: volume starts, u32 line numbers ended by −1 (markup `~v`; shown on
  the progress bar).
- +0x58/+0x5C/+0x60: picture offsets (u32, relative to +0x5C), picture
  data and count. A JPEG record is `02 ww hh` followed by the JPEG file
  unchanged; a BMP record is `01 ww hh` followed by the pixels as BGR555
  (each channel's low 3 bits dropped), top row first.
- +0x64: the link table: for each link number, the line of the first
  `~t{name}` of that name, or −1 if there is none. No terminator; the table
  ends where +0x7C begins.

**Stale table tails.** Makebook reuses the buffers of the +0x48 and +0x4C
tables from one book to the next while it runs, and writes them out whole.
So after a table's own −1, a book can carry entries left over from books
made earlier in the same session (for example `[0, −1, 8295, −1]`, where
8295 is from a book built before). The engine stops at the first −1. We
write no tail; the tests copy it from the original book.
- +0x7C: song offset table, one u32 per song, relative to +0x80.
- +0x80: songs, one after another (not aligned): the percussion channel
  (one byte, 0-based), then the song as a MIDI file (see "Songs" below).
  The section is padded to 4 bytes.
- +0x84: number of songs. Songs are numbered by file name as written, in
  order of first use by `~p`, `~ms`, `~mc` or `~mt`.
- +0x88: MIDI instrument table (0x2B8 bytes) and +0x8C (= +0x88 + 0x2B8):
  instrument samples. Together these are Makebook's `midiinst.dat`, copied
  whole, and only into books with songs; otherwise both fields are 0.
- +0x90: music records, 12 bytes each, three u32s `(line, 0, song)`:
  record 0 is the splash screen's song (`~ms`) and record 1 the cover's
  (`~mc`), both with line 0, or all `FF` if not set; then one record per
  `~mt{file}` (`line` = the line it is on) or `~mt{}` (song −1: music off
  from that line), in text order; then a record of all `FF`. A book without
  music has three `FF` records.

### Order of the book data

After the template, Makebook writes: line lookup table (+0x3C), block
records (+0x44), `~c` lines (+0x48), volume starts (+0x4C), text (+0x34),
glyphs (+0x28), picture table (+0x58), picture data (+0x5C), link table
(+0x64), song offsets (+0x7C), songs (+0x80), MIDI instruments (+0x88) and
samples (+0x8C), then the +0x90 records. Sections start on 4-byte
boundaries, padded with zeros. Books made with the "fix size" option are
padded with zeros to a power of two.

### Grouping and glyph numbering

- Lines go into blocks greedily: a block takes lines while its
  decompressed size (each line is 1 + length bytes) stays at or under
  4,096 bytes. (Checked against every block of 28 books.)
- Non-ASCII characters are numbered (`80 nn`) in order of first appearance
  in the book.

Not decoded yet: where (if anywhere) `~i` is recorded. No field changes
with it, and books with `~i` rebuild byte for byte without it. (This
project's reader takes it from +0x98, which only our builder writes, and
only on our template.)

### Songs

Makebook converts each MIDI file for the reader's music engine. The result
is a format 0 file with one track, whose ticks are 1/60 s frames (header
`MThd 00000006 0000 0001 001E`, no tempo event: 30 ticks a beat at the
default 500,000 µs a beat). The conversion, from Makebook's code:

- Format 0, 1 and 2 files are read; a format 2 file counts as one track.
  Chunks other than `MTrk` are skipped. At most 48 tracks. SMPTE time
  division isn't handled.
- All tracks are played together, a tick at a time. An event's time is the
  ticks since the last event written, turned into frames ×256 with the
  tempo in force when it is written: `frames256 += (tempo / 16) · ticks · 30
  / (division · 122)`, in 32-bit unsigned arithmetic (so a gap of more than
  about 2³²/(30 · tempo/16) ticks wraps; about 4,580 ticks at 120 bpm). The
  whole frames (`frames256 >> 8`) are written as the delta time and the
  rest carried. The first event is counted from tick 1, so it comes a
  tick late.
- Events kept: note off (only if the note is sounding on that channel),
  note on (only if not sounding; velocity 0 only if sounding), program
  change, pitch bend, and controllers 5, 6, 7, 37, 38, 100 and 101.
  Dropped: aftertouch, channel pressure, other controllers, system and meta
  events. Output uses running status.
- Meta events: end of track (`FF 2F`) ends the track; tempo (`FF 51`) sets
  the tempo, but Makebook reads its first byte three times, so `07 A1 20`
  gives 0x070707. A track that ends without `FF 2F` makes the file fail.
- System exclusive (`F0`): Makebook skips data from the *start of the
  track* rather than from the current position (one byte, or if it is
  below 0x80, up to and including the next byte of 0x80 or more), and the
  current position stays where it is. `F1`/`F3` skip one byte, `F2` two,
  and status bytes `F0`–`FE` take over the running status. Makebook then
  picks the system message by the byte it read, so a data byte under such
  a running status is no event at all: it is left in place and read as the
  next delta time. (Verified with generated songs covering each rule in
  this list.)
- Delta times are written as 7-bit groups, high first, but zero groups other
  than the last are left out (so 16,384 frames or more can come out wrong).
- The track ends with `00 FF 2F 00`, and its length is filled in.
- Percussion channel: 9 (MIDI channel 10), unless channel 15 is used and
  has no program change, in which case 15; but 9 again if channel 9 is
  used without a program change. "Used" counts any status byte with that
  channel, including `F0`–`FE` by their low nibble.

A song that can't be read or converted is left out with "Error in file
…", and its markup ignored (a `~p` link's end code is still written).

**Fixed conversion** (`--fix-midi`, this project's option): the same
output format and event filtering, without the bugs above. Tempo events
are read whole; System Exclusive (`F0` and `F7`) is skipped by its length
from the current position, and system messages don't take over the
running status; times are computed without overflow, in the GBA's real
frames (16,777,216 / 280,896 = 59.73 a second, where Makebook counts 60);
delta times are written in full; the first event comes on time; a track
that runs out without `FF 2F` ends there; SMPTE time divisions are
converted; and the percussion channel is guessed from channel messages
only. Books with songs then differ from Makebook's.

## GB book ROMs

Verified by rebuilding 17 of the 20 Makebook 4.92 GB books in the corpus
byte for byte, apart from the stale bytes noted below. The other three
have sources edited after they were built. (The 2.3b engine, `book.asm`, is an older
64 KB MBC1 format, not covered here.)

### Overall layout

1. Banks 0–7: the template `book.gb` (128 KB, titled `GB CLASSICS`), copied
   whole.
2. From bank 8: text banks. Banks 0x20, 0x40 and 0x60 are left as zeros;
   the text skips them.
3. Then the glyph banks. A zero bank is put first if the next bank number
   is a multiple of 0x20.
4. Zeros, up to a power-of-two size.

### Header

| Offset | Value |
|---|---|
| 0x134–0x142 | cartridge title, 15 bytes, zero-padded (see below) |
| 0x147 | cartridge type, from Makebook's list of standard codes (default 0x1B, MBC5 + RAM + battery) |
| 0x148 | ROM size code: log2(size / 32 KB) |
| 0x149 | RAM size, standard codes (default 0x01) |
| 0x14D | header checksum: −(0x19 + sum of 0x134–0x14C), as usual |
| 0x14E–0x14F | global checksum, big-endian, as usual |
| 0x150 | scroll-bar language: 0 English, 1 Finnish, 2 German, 3 French, 4 Swedish, 5 Italian, 6 Dutch, 7 Danish, 8 Norwegian, 9 Spanish, 10 Portuguese, 11 Catalan, 12 Korean, 13 Chinese, 14 Polish, 15 Russian, 16 Greek, 17 Icelandic, 18 Icons, 19 Japanese, 20 Hebrew |
| 0x151 | font height |
| 0x152 | line height: font height + font header byte 10 (0 in every known font) |
| 0x153–0x154 | first text bank (8), u16 LE |
| 0x155–0x156 | first glyph bank, u16 LE |
| 0x157–0x15A | `01 00 02 00` |
| 0x15B | "Splash Count" (3; the dialog's box is disabled for GB books) |
| 0x15C–0x15F | number of text lines (not counting the title rows), u32 LE |

Makebook's dialog has no other GB settings that change the book: "Round
up ROM Size" and "Use SRAM" are always on for GB, "Fix Header" is
unavailable, and the GB build ignores "Compress text" (GB text is always
uncompressed). "Centralise Title" puts spaces in front of each title line:
(screen width − the trimmed line's width) / space width / 2, rounded down.
On GB with a font taller than 8 pixels, it leaves the second line alone.

Makebook capitalizes the cartridge title with the C library's `toupper`
on signed characters, so a byte of 0x80 or more comes out 0x80 lower (’,
0x92, becomes 0x12). In the samples, the title is "BR" and the first 13
characters of the book's title, padded with spaces.

### Text banks

Each text bank starts with a table of 14-byte sector records, ended by
`00 00`, or by `FF FF` in the last text bank:

| Offset | Size | Field |
|---|---|---|
| 0 | 2 | sector number, from 1 |
| 2 | 2 | offset of the sector in the bank |
| 4 | 2 | length in bytes |
| 6 | 2 | number of lines |
| 8 | 2 | chapter number in the volume; bit 0x8000 = a chapter starts here, 0x4000 = a volume starts here |
| 10 | 4 | number of the sector's first text line |

A bank's first sector starts at `(table length + 2 + 0x20) & ~0xF`; the
sectors follow one another. A sector is a run of lines, each a length byte
and then the line's bytes, uncompressed. Sector 1 starts with two title
rows (the book's title and author lines, in the same encoding). They count
in the sector's line count but not in the line numbers.

Lines are encoded as on the GBA: printable ASCII as itself, other
characters as `80 nn` (glyph 0x60 + nn, numbered in order of first use,
the title rows last), and `01 x` to set the pen. GB books have no
pictures in the GBA sense, links or songs (see "Pictures" below).

**Filling** (Makebook's `FillBank`). A sector takes lines while it holds
fewer than 0xF80 bytes and fewer than 99 lines, and the bank holds less than
0x3F00 bytes. A bank takes another sector while more than 200 bytes are
free. A `~c` or `~v` line ends the sector before it, so it starts a new
one:

- The chapter count starts at −1, and the first text line sets it to 0.
- `~c` while it is −1 sets the chapter flag and the count to 1. Otherwise
  it ends the sector, and the next sector gets the chapter flag and the
  count plus 1.
- `~v` while it is −1 sets the volume flag and the count to 1. Otherwise
  it sets the count to 0 at once (in the record of the sector it ends) and
  ends the sector, and the next sector gets the volume flag.
- At the end of the text, a sector with no lines gets an empty one.
- A sector with no lines makes no record. The flags are cleared by the
  next record written.

Makebook builds each bank in a buffer on the stack that it never clears,
and writes the buffer out whole. So the rest of each bank after its last
sector holds whatever an earlier, fuller bank left there, or, past that,
uninitialized stack memory (pointer-like values that change from run to
run). Our builder writes zeros.

### Glyph banks

Glyph records in the font's v1 form (33 bytes: width, then 16 rows of two
bytes): ASCII 0x20–0x7F, then the book's other glyphs by number. 0x3FF0
bytes (496 records) fill a bank, followed by 16 zero bytes. There are
`floor(records × 33 / 0x3FF0) + 1` glyph banks.

### Layout

As on the GBA (see "Layout" above), with the GB's sizes: a 160 px screen,
words wrapping at x ≤ 158 (159 on an indented first line), and the word
cutter taking characters while the width counted twice is under 159, with
hyphens from 150. Link, song and target markup and `~t` are left out.

The word reader's widths make some pieces look narrower than they are.
In Narnia, `“OH-MY-FATHER-AND--` is 169 px wide but counts as 146, so it
fits on an indented first line (13 + 146 ≤ 159).

### Pictures

The GB reader takes only BMPs (`~b{file}`). Makebook checks that a GB
picture has the usual 40-byte BMP header, 1 bit per pixel, a width of
exactly 160 pixels ("BMP is not 160 wide") and a height that is a whole
number of lines (the line height, as in header 0x152).

The picture is cut into tiles 16 pixels wide and one line high, ten
across. Each tile becomes a glyph of its own, numbered like a character
(`80 nn`). Tiles are never shared, even blank ones. A tile's record is
width 16 and then its rows, two bytes a row, with the BMP's bits copied as
they are: the palette is ignored, so a 1 bit is drawn dark. Rows past the
line height are zero. Each row of tiles is a line starting `01 00`. Lines
around the picture follow the GBA's rules, so the text after it continues
unindented.

Makebook opens a GB picture by its name as written, relative to Windows'
current folder (often the text file's folder, but not always), and reads
only the first 4 KB of it: enough for 201 rows of a 160-pixel-wide
picture. Our builder looks for pictures next to the text file.

In place of any other picture, a JPEG of any size or a file it can't open,
Makebook shows a message ("can't use JPGs with original Gameboy", "can't
open bitmap file …") and puts two empty, indented lines (`01 0D`). The text
after it is indented, as at a paragraph start, and so is the empty line
that closes its paragraph.

## Markup

Tags in the source text (4.92b; a GB book drops the link and song tags):

| Tag | Meaning |
|---|---|
| `~v` | start of a volume (shown on the progress bar); no indent |
| `~i` | index (table of contents); no indent |
| `~c` | no indent; the line is listed in +0x48 |
| `~t{name}` | link target |
| `~g{name}` … `~/g` | link to the target `name` |
| `~b{file}` | picture (JPEG or BMP, relative to the text file) |
| `~p{file}` … `~/p` | link that plays a song (MIDI file) |
| `~ms{file}` | song for the splash screen |
| `~mc{file}` | song for the cover |
| `~mt{file}` | background song from this line on; `~mt{}` stops it |

Older versions also used `~~` for a chapter. Placement inside a paragraph
matters; see the layout rules above.

Our builder adds `~*` … `~/*` for italics and `~**` … `~/**` for bold,
which Makebook doesn't have (it shows them as text). Styled characters
are glyphs of their own in the book's table (`80 nn`), from an italic or
bold font, or slanted or thickened; see `crates/makebook/src/style.rs`.
