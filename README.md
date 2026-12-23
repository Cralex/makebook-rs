# makebook-rs

A cross-platform reimplementation of **Makebook**, Pat Crowe's tool for turning
text into ebook ROMs for the Game Boy Color and Game Boy Advance. The goal is
compatibility with Makebook 4.92b's files and features, and a codebase that
can go further.

This is an independent project. It does not contain or redistribute any part
of the original Makebook (program, reader engines, fonts or tables).

## Status

Early work. What works today:

- Reading and writing Makebook fonts (`.gbf`): 4.x (v1) fonts round-trip
  byte for byte, 2.x Western (v0) fonts load and convert to v1.

Planned:

1. Code page tables, markup parsing, and building GB and GBA books from a
   reader engine template you supply from your own copy of Makebook.
2. A graphical editor with a font editor, and import from bitmap, HTML, RTF
   and PDF.
3. New, freely licensed GB and GBA reader engines, so no original files are
   needed.

## Usage

```sh
cargo run -- font info Font_12.gbf
cargo run -- font show Font_12.gbf "Hello"
cargo run -- font convert old.gbf new.gbf
```

## Testing against the original

Some tests compare output with files from the original Makebook 4.92b
distribution. They are not in this repository. Extract the distribution to
`reference/makebook-4.92b/` (or set `MAKEBOOK_REFERENCE` to a folder that
contains it) and run `cargo test`. The tests skip when the files are missing.

## Formats

See [docs/formats.md](docs/formats.md).

## License

MIT. See [LICENSE](LICENSE).
