//! Debug helper: show where recompressing a book's blocks differs from the original.
use makebook::gba::{compress, Book};
fn main() {
    let path = std::env::args().nth(1).expect("usage: recompress_diff BOOK.gba");
    let rom = std::fs::read(path).unwrap();
    let book = Book::new(&rom).unwrap();
    for (i, b) in book.blocks().unwrap().iter().enumerate() {
        let raw = book.block_data(b).unwrap();
        let Ok(text) = compress::decompress(raw) else { println!("block {i}: does not decode"); continue };
        let ours = compress::compress(&text);
        if ours != raw {
            let at = ours.iter().zip(raw).position(|(a, b)| a != b).unwrap_or(ours.len().min(raw.len()));
            println!("block {i}: lines {}+{} sizes ours {} theirs {}, first difference at byte {at}", b.first_line, b.line_count, ours.len(), raw.len());
            println!("  theirs: {:02x?}", &raw[at.saturating_sub(4)..(at + 12).min(raw.len())]);
            println!("  ours:   {:02x?}", &ours[at.saturating_sub(4)..(at + 12).min(ours.len())]);
        }
    }
}
