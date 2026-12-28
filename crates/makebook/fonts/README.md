# Built-in fonts

makebook comes with these fonts, so books can be made without any of
Makebook's files. Each is an ordinary Makebook font (`.gbf`, see
`docs/formats.md`) compressed with zlib, apart from Pocket 8, which is kept
as text art that `makebook font import` reads (`pocket-8.txt`). `makebook font show unifont "א"`
and the other `font` commands take their names, as do `--font` and
`--fallback-font`.

| Name | Font | Line | Covers |
|---|---|---|---|
| `ark-pixel-10` | Ark Pixel 10px, proportional (latin) | 14 pixels | Latin, Greek, Cyrillic, kana |
| `ark-pixel-12` | Ark Pixel 12px, proportional (latin) | 16 pixels | as above, larger, and most Chinese characters |
| `pocket-8` | Pocket 8, proportional | 8 pixels | ASCII, Latin-1 and the rest of Windows-1252 |
| `unifont` | GNU Unifont | 16 pixels | almost every script in Unicode's first 65,536 characters |

With no `--font`, a GBA book uses `ark-pixel-10`, or `unifont` for text
mostly in Chinese, Japanese or Korean, with `unifont` for any character the
font lacks. A GB book on this project's reader uses `pocket-8` when it has
every letter of the text, with `unifont` for other characters (which lose
the pixels that don't fit its 8-pixel line), and otherwise the same fonts
as a GBA book.

## Sources and licences

- **Pocket 8** was drawn for makebook and is under its MIT licence. Its
  capitals take rows 1–6 of the line, small letters rows 3–6 and
  descenders row 7; row 0 is the gap between lines, which accents on
  capitals use. Accented capitals are a row shorter to leave room for
  their accents. Each glyph is as wide as its pixels plus a column of
  space.

- **Ark Pixel** 2026.11.10, by TakWolf,
  <https://github.com/TakWolf/ark-pixel-font>, under the SIL Open Font
  License 1.1: [OFL-ark-pixel.txt](OFL-ark-pixel.txt).
- **GNU Unifont** 18.0.02, by Roman Czyborra, Paul Hardy and others,
  <https://unifoundry.com/unifont/>, dual-licensed under the SIL Open Font
  License 1.1 and the GNU GPL 2 or later with the font embedding exception;
  makebook uses it under the OFL: [OFL-unifont.txt](OFL-unifont.txt).

The OFL lets these fonts be used, changed and passed on with software, but
not sold by themselves, and changed versions keep the OFL. Neither font
declares a Reserved Font Name. A book made with them holds some of their
glyphs; the OFL places no restriction on documents made with a font.

## How they were made

Pocket 8 needs no making: `pocket-8.txt` is the font, edited by hand, and
makebook reads it when it starts using the font. For the others,
`tools/make-fonts.sh` downloads the releases above (checking their SHA-256
sums) and converts the BDF files with `makebook font import`. The changes
from the originals:

- Glyphs are placed in a line of the font's own height (ascent + descent),
  baseline as in the font. Glyphs over 16 pixels wide, characters beyond
  U+FFFF, and the pixels of the few letters with two stacked accents that
  reach outside the line, are left out, as Makebook fonts can't hold them.
- Ark Pixel 10px's Chinese characters (about 1,000 of 21,000) are removed,
  so that Chinese text comes from Unifont in one style.
- Combining marks (Hebrew points, Arabic vowels, accents) are marked as
  combining, as Makebook's fonts mark them.
