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
