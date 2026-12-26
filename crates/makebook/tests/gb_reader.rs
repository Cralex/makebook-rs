//! GB books built on this project's GB reader (`crates/reader-gb`).

use makebook::gb::{self, Book, Options, BANK, READER};
use makebook::Font;

fn font() -> Font {
    let mut font = Font::new("test", 12);
    for g in font.glyphs.iter_mut().skip(0x20).take(0x60) {
        g.width = 6;
        g.rows[2] = 0xF800;
    }
    font
}

#[test]
fn books_start_after_the_two_bank_reader() {
    assert!(gb::is_ours(READER));
    assert_eq!(READER.len(), 2 * BANK);
    let source: String = (1..=500).map(|n| format!("~cChapter {n}\n\nLine {n} of the book.\n\n")).collect();
    let opts = Options { title1: "Title".into(), title2: "Author".into(), ..Options::default() };
    let built = gb::build(READER, &font(), &source, &opts).unwrap();
    let rom = &built.rom;
    assert_eq!(&rom[..2 * BANK][..0x134], &READER[..0x134], "the reader is copied");
    assert!(gb::is_ours(rom));
    let book = Book::new(rom).unwrap();
    assert_eq!(book.first_text_bank(), 2);
    assert_eq!(book.line_count() as usize, built.lines.len());
    let lines = book.lines().unwrap();
    assert_eq!(lines.len(), built.lines.len() + 2, "with the title rows");
}

#[test]
fn the_index_line_is_written_for_the_reader() {
    let source: String = (1..=50).map(|n| if n == 20 { "~iContents\n\n".to_string() } else { format!("Line {n}.\n\n") }).collect();
    let opts = Options { title1: "Title".into(), title2: "Author".into(), ..Options::default() };
    let built = gb::build(READER, &font(), &source, &opts).unwrap();
    let index = u32::from_le_bytes(built.rom[0x170..0x174].try_into().unwrap());
    assert!(index > 0, "an index is marked");
    let lines = Book::new(&built.rom).unwrap().lines().unwrap();
    // Line numbers don't count the two title rows.
    let line = &lines[index as usize - 1 + 2];
    assert!(line.1.windows(8).any(|w| w == b"Contents"), "{line:?}");
    // Without `~i`, 0.
    let plain = gb::build(READER, &font(), "Text.\n", &opts).unwrap();
    assert_eq!(&plain.rom[0x170..0x174], &[0; 4]);
}

#[test]
fn the_scroll_bar_labels_are_written_for_the_reader() {
    let labels = |opts: &Options| {
        let built = gb::build(READER, &font(), "Text.\n", opts).unwrap();
        (built.rom[0x180..0x200].to_vec(), built.warnings)
    };
    let base = Options { title1: "Title".into(), title2: "Author".into(), ..Options::default() };
    // English: the reader's own.
    assert_eq!(labels(&base).0, [0; 0x80]);
    // German: each a length and its text.
    let (german, _) = labels(&Options { scroll_language: 2, ..base.clone() });
    assert_eq!(&german[..22], b"\x05Zeile\x05Seite\x04Kap.\x04Band");
    // Your own.
    let custom = Options { scroll_labels: Some(["a".into(), "bb".into(), "c".into(), "d".into()]), ..base.clone() };
    assert_eq!(&labels(&custom).0[..9], b"\x01a\x02bb\x01c\x01d");
    // Icons: drawn glyphs, `80 n`.
    let (icons, _) = labels(&Options { scroll_language: 18, ..base.clone() });
    assert_eq!(&icons[..3], &[2, 0x80, 0]);
    // Russian in a font without Cyrillic: English, with a warning.
    let (russian, warnings) = labels(&Options { scroll_language: 15, ..base });
    assert_eq!(russian[0], 0);
    assert!(warnings.iter().any(|w| w.contains("scroll bar")), "{warnings:?}");
}

#[test]
fn splash_screens_are_stored_as_tiles_for_the_reader() {
    use makebook::gba::build::Splash;
    use makebook::image::Image;
    // White, 8 pixels square, in the middle of a black screen.
    let white = Image { width: 8, height: 8, rgb: vec![(255, 255, 255); 64] };
    let opts = Options {
        title1: "Title".into(),
        title2: "Author".into(),
        splashes: vec![Splash { image: white.clone(), frames: 90 }; 3],
        ..Options::default()
    };
    let built = gb::build(READER, &font(), "Text.\n", &opts).unwrap();
    let rom = &built.rom;
    let bank = usize::from(u16::from_le_bytes([rom[0x174], rom[0x175]]));
    assert_eq!(rom[0x176], 3);
    let len = 16 + 360 * 16;
    for i in 0..3 {
        let at = (bank + i / 2) * BANK + (i % 2) * len;
        assert_eq!(&rom[at..at + 2], &90u16.to_le_bytes(), "frames");
        let tiles = &rom[at + 16..at + len];
        // Black is colour 3 (both planes set); the picture covers x 76-83,
        // y 68-75: tiles in columns 9 and 10, across the halves.
        assert_eq!(&tiles[..16], &[0xFF; 16], "a black tile");
        let tile = |half: usize, col: usize, row: usize| &tiles[(half * 180 + col * 9 + row) * 16..][..16];
        // Column 9, the top half's last row (y 64-71): rows 4-7 white at
        // x 76-79 (bits 3-0 clear).
        assert_eq!(tile(0, 9, 8)[8..], [0xF0; 8]);
        // Column 10, the bottom half's first row (y 72-79): rows 0-3 white
        // at x 80-83.
        assert_eq!(tile(1, 10, 0)[..8], [0x0F; 8]);
    }
    // Not on Makebook's reader.
    let template = vec![0u8; 0x20000];
    assert!(gb::build(&template, &font(), "Text.\n", &opts).is_err());
}

#[test]
fn links_are_kept_for_the_reader() {
    let mut source = String::from("~g{end}To the end~/g and ~g{nowhere}nowhere~/g.\n\n");
    source.extend((1..=40).map(|n| format!("Line {n}.\n\n")));
    source.push_str("~t{end}The end.\n");
    let opts = Options { title1: "Title".into(), title2: "Author".into(), ..Options::default() };
    let built = gb::build(READER, &font(), &source, &opts).unwrap();
    let rom = &built.rom;
    let bank = usize::from(u16::from_le_bytes([rom[0x178], rom[0x179]]));
    assert_eq!(u16::from_le_bytes([rom[0x17A], rom[0x17B]]), 2);
    let target = u32::from_le_bytes(rom[bank * BANK..bank * BANK + 4].try_into().unwrap());
    let lines = Book::new(rom).unwrap().lines().unwrap();
    assert!(lines[target as usize + 2].1.windows(7).any(|w| w == b"The end"));
    assert_eq!(&rom[bank * BANK + 4..bank * BANK + 8], &[0xFF; 4], "a missing target");
    assert!(built.warnings.iter().any(|w| w.contains("nowhere")), "{:?}", built.warnings);
    // The first line starts the link: `04 01` and its number.
    assert!(lines[2].1.windows(6).any(|w| w == [4, 1, 0, 0, 0, 0]), "{:?}", lines[2].1);
}
