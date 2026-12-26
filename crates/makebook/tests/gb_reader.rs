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
