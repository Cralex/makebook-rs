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

The layout of the book data itself (text encoding and compression, line
table, glyphs, pictures, MIDI) is not decoded yet.

## GB book ROMs

Not examined yet for 4.92b. The 2.3b engine (`book.asm`) is a 64 KB MBC1 ROM
titled `GB CLASSICS`; the 4.92b template is 128 KB with MBC1 + RAM.

## Markup

Text can contain tags, for example `~b{picture.bmp}` to insert a picture.
The full tag set is described in Makebook's help file; to be documented here.
