# makebook-rs

A cross-platform reimplementation of **Makebook**, Pat Crowe's tool for turning
text into ebook ROMs for the Game Boy, Game Boy Color and Game Boy Advance. The goal is
compatibility with Makebook 4.92b's files and features, and a codebase that
can go further.

This is an independent project. It does not contain or redistribute any part
of the original Makebook (program, reader engines, fonts or tables).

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
- Songs: MIDI files converted as Makebook converts them, for play links
  (`~p`) and splash, cover and background music (`~ms`, `~mc`, `~mt`).
  Books with songs also need `midiinst.dat` from your copy of Makebook.
- Building GB books from text, with `book.gb` from Makebook 4.92b: the same
  layout, chapters and volumes, and 1-bit BMP pictures. GB books have no
  links or songs. Books rebuild byte for byte the same as Makebook's, apart
  from leftover bytes at the end of each bank (see `docs/formats.md`).
- Right-to-left text (Hebrew and Arabic, code pages 1255 and 1256), laid
  out as Makebook does: lines reversed and right-aligned, Arabic letters
  shaped. Give `--code-page 1255` or `--code-page 1256`, also for a UTF-8
  file.
- CJK text (Japanese, Chinese and Korean, code pages 932, 936, 949 and
  950), laid out as Makebook does: lines broken at any character, with its
  line-break rules for punctuation. Give the code page with `--code-page`.

Planned:

1. A graphical editor with a font editor, and import from bitmap, HTML, RTF
   and PDF.
2. New, freely licensed GB and GBA reader engines, so no original files are
   needed.
3. An option to convert songs without Makebook's MIDI bugs (tempo changes
   misread, System Exclusive skipped from the wrong place and its data bytes
   read as delays, 32-bit overflow on
   long gaps, missing zero groups in long delta times; see
   `docs/formats.md`), keeping the compatible conversion as the default.
4. Accept more picture files than Makebook does (GB pictures of any width or
   height, other BMP types, converting colour to 1 bit), as an option beside
   Makebook's checks.

## Usage

```sh
cargo run --release -- book build mybook.txt --template book.gba --font Font_12.gbf \
    --title "My Book" --author "by Me"
cargo run --release -- book build mybook.txt --template book.gb --font Font_16.gbf \
    --title "My Book" --author "by Me"
cargo run -- book text mybook.gba
cargo run -- font info Font_12.gbf
cargo run -- font show Font_12.gbf "Hello"
cargo run -- font convert old.gbf new.gbf
```

## Testing against the original

Some tests compare output with files from the original Makebook 4.92b
distribution. They are not in this repository. Extract the distribution to
`reference/makebook-4.92b/` (or set `MAKEBOOK_REFERENCE` to a folder that
contains it) and run `cargo test`. The tests skip when the files are missing.

`cargo test --release` also runs slower tests over every book under
`reference/`: it recompresses every text block, and it rebuilds each book
that has its `.txt` source next to it and compares the result byte for
byte.

## Formats

See [docs/formats.md](docs/formats.md).

## License

MIT. See [LICENSE](LICENSE).
