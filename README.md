# makebook-rs

A cross-platform reimplementation of **Makebook**, Pat Crowe's tool for turning
text into ebook ROMs for the Game Boy, Game Boy Color and Game Boy Advance. The goal is
compatibility with Makebook 4.92b's files and features, and a codebase that
can go further.

This is an independent project. It does not contain or redistribute any part
of the original Makebook (program, reader engines, fonts or tables). It has
a GBA reader engine of its own, freely licensed like the rest, and comes
with free fonts, so GBA books need nothing from Makebook.

## Status

Early work. What works today:

- Reading and writing Makebook fonts (`.gbf`): 4.x (v1) fonts round-trip
  byte for byte, 2.x Western (v0) fonts load and convert to v1.
- Building GBA books from text, with the reader engine template from your
  own copy of Makebook 4.92b: markup (volumes, index, links and targets,
  JPEG and BMP pictures, songs), Makebook's layout and its text
  compression (or none, with `--no-compress`). Books rebuild byte for byte
  the same as Makebook's, apart from the registration fields. One
  difference: Makebook sometimes writes a compressed block the reader
  can't decode, which shows as garbled text. We store such a block
  uncompressed instead.
- Free fonts built in ([crates/makebook/fonts](crates/makebook/fonts)):
  Ark Pixel 10px and 12px (proportional, Latin, Greek, Cyrillic, kana) and
  GNU Unifont (almost every script), all under the SIL Open Font License,
  and Pocket 8, an 8-pixel font for Western European text drawn for this
  project (MIT). With no `--font`, a GBA book uses Ark Pixel 10px, with
  Unifont for characters it lacks, or Unifont throughout for text mostly
  in Chinese, Japanese or Korean; a GB book uses Pocket 8 when it has
  every letter of the text. `--font ark-pixel-12` gives larger text.
  `font import` makes a Makebook font from any BDF bitmap font.
- A GBA reader of its own (early; see [docs/reader.md](docs/reader.md)):
  books are built on it unless `--template` gives Makebook's. It reads
  text, links, chapters, volumes and pictures, plays music, has bookmarks
  and settings, and shows splash screens of your own (`--splash`), which
  Makebook can't.
- Songs: MIDI files converted as Makebook converts them, for play links
  (`~p`) and splash, cover and background music (`~ms`, `~mc`, `~mt`).
  This project's reader plays them with instruments of its own; books on
  Makebook's template also need `midiinst.dat` from your copy of Makebook.
  `song render` plays a MIDI file as the reader would, into a WAV file.
  `--fix-midi` converts songs without Makebook's MIDI bugs, so they play
  at their real speed (by default they are converted exactly as Makebook
  converts them).
- Building GB books from text, with `book.gb` from Makebook 4.92b: the same
  layout, chapters and volumes, and 1-bit BMP pictures. GB books have no
  links or songs. Books rebuild byte for byte the same as Makebook's, apart
  from leftover bytes at the end of each bank (see `docs/formats.md`).
- A GB reader of its own (early; see [docs/reader-gb.md](docs/reader-gb.md)):
  `--gb` builds a GB book on it, in the built-in fonts (16 lines a screen
  in Pocket 8), with no Makebook
  files. It reads text, links, chapters and volumes, with four colour
  schemes, bookmarks and settings, splash screens, pictures (PNG, JPEG or
  BMP, dithered to black and white), the scroll bar in Makebook's
  languages, and saves your place. It draws the pages before and after the
  one shown ahead, so most page turns show at once.
- Right-to-left text (Hebrew and Arabic), laid out as Makebook does:
  lines reversed and right-aligned, Arabic letters shaped.
- CJK text (Japanese, Chinese and Korean), laid out as Makebook does: lines
  broken at any character, with its line-break rules for punctuation.
  Books on this project's readers can use 4,096 different characters
  beyond ASCII; Makebook's take 256, too few for most Chinese or Japanese
  books.
- No encodings to manage. Makebook asks for a code page when it opens a
  text, and that code page also decides the layout: Hebrew is right to left
  only when read as 1255. Here, the encoding and the layout are separate,
  and both are worked out from the text. UTF-8 and UTF-16 are read as
  they are, and an older encoding is guessed. The layout (the "writing":
  western, hebrew, arabic, japanese, chinese or korean) comes from the
  script most of each paragraph is in, so one book can mix them: an
  English book quoting Hebrew, or a Japanese one with English notes.
  `--code-page` and `--writing` override them and set one writing for the
  whole book; `--code-page` alone sets both, as in Makebook.
- Fallback fonts (`--fallback-font`, more than once to try several) for
  characters the book's font lacks. The build lists any character no font
  has, which would show as a blank. Makebook's own fonts fill characters
  they lack with blank glyphs, so it never warned: Font_12, for example,
  has no Arabic; of Makebook's fonts only Font_16 does. Fallback glyphs
  are moved to stand on the book font's baseline, but the reader draws
  only the book font's height, so a taller font's tails can be cut off;
  the build names the characters that lose pixels. (Font_16's Arabic in a
  Font_12 book: four letters lose the ends of their tails.)
- Italics and bold, which Makebook doesn't have: `~*italic~/*` and
  `~**bold~/**`, and with `--markdown`, Markdown's `*italic*`, `_italic_`,
  `**bold**`, `__bold__` and `***both***` too (as in Markdown exports and
  Project Gutenberg texts). Each styled character is a glyph of its own:
  from an italic or bold font (`--italic-font`, `--bold-font`), or else the
  regular glyph slanted or thickened. A character that looks the same
  styled (such as an italic comma) stays as it is, so it doesn't use one
  of a book's glyphs beyond ASCII (256 on Makebook's readers, 4,096 on
  this project's). The build reports how many of them a book uses: a full set of letters and digits in one style takes 62.

Planned:

1. A graphical editor with a font editor, and import from bitmap, HTML, RTF
   and PDF.
2. Accept more picture files than Makebook does in GB books on Makebook's
   template too (this project's GB reader takes PNG, JPEG and any BMP), as
   an option beside Makebook's checks.

## Usage

```sh
# On this project's reader, in its built-in fonts, with two splash screens
# shown for 3 seconds each:
cargo run --release -- book build mybook.txt \
    --title "My Book" --author "by Me" --splash logo.png --splash cover.png --splash-seconds 3
# A GB book, on this project's GB reader:
cargo run --release -- book build mybook.txt --gb --title "My Book" --author "by Me"
# Larger text:
cargo run --release -- book build mybook.txt --font ark-pixel-12 --fallback-font unifont ...
# What the reader shows after pressing A twice and Down three times:
cargo run --release -- book preview mybook.gba page.png --keys "a,a,down*3"
# On Makebook's reader engines:
cargo run --release -- book build mybook.txt --template book.gba --font Font_12.gbf \
    --title "My Book" --author "by Me"
cargo run --release -- book build mybook.txt --template book.gb --font Font_16.gbf \
    --title "My Book" --author "by Me"
# A text in an encoding the guess gets wrong, or an ASCII text Makebook
# would have laid out right to left:
cargo run --release -- book build old.txt --code-page 1251 ...
cargo run --release -- book build ascii.txt --writing hebrew ...
# Italics and bold from Markdown, italics drawn with an italic font:
cargo run --release -- book build mybook.txt --template book.gba --font Font_12.gbf \
    --markdown --italic-font Font_12_italic.gbf
# An italic font from one that draws italics in place of À–ÿ, such as
# https://github.com/Cralex/Gameboy-Book-Reader-Combo-Font:
cargo run --release -- font remap Font_12_w_italics1.gbf Font_12_italic.gbf \
    --from "ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖ×ØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõö÷øùúûüýþÿ" \
    --to "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz1234567890!?"
cargo run -- book text mybook.gba
cargo run -- font info Font_12.gbf
cargo run -- font show Font_12.gbf "Hello"
cargo run -- font convert old.gbf new.gbf
# A font from a BDF bitmap font, moved up a row past an empty one:
cargo run -- font import pixel.bdf pixel.gbf --ascent 10
cargo run -- font show unifont "שלום"
```

## Testing against the original

Some tests compare output with files from the original Makebook 4.92b
distribution. They are not in this repository. Extract the distribution to
`reference/makebook-4.92b/` (or set `MAKEBOOK_REFERENCE` to a folder that
contains it) and run `cargo test`. The tests skip when the files are missing.

`cargo test --release` also runs slower tests over every book under
`reference/`: it recompresses every text block, and it rebuilds each book
that has its `.txt` source next to it and compares the result byte for
byte. It also reports which books needed settings other than the detected
encoding and writing.

## Formats

See [docs/formats.md](docs/formats.md).

## License

MIT. See [LICENSE](LICENSE).
