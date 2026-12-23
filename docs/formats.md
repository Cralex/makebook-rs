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
- `0x10000` onward: a configuration block. Seen so far:
  - pointers into the book data (`0x08xxxxxx` ROM addresses);
  - constants `ffffffff 78563412 78563412 f0debc9a`;
  - `0x100A0`: a name, `Administrator` in both samples (probably the
    registered user or the Windows user name);
  - `0x10100`: the book title as a length-prefixed string;
  - `0x10200`: the author line as a length-prefixed string.

The layout of the book data (text, line index, glyphs, pictures, MIDI,
compression) is not decoded yet.

## GB book ROMs

Not examined yet for 4.92b. The 2.3b engine (`book.asm`) is a 64 KB MBC1 ROM
titled `GB CLASSICS`; the 4.92b template is 128 KB with MBC1 + RAM.

## Markup

Text can contain tags, for example `~b{picture.bmp}` to insert a picture.
The full tag set is described in Makebook's help file; to be documented here.
