//! The reader reads every line of the reference GBA books (not in the
//! repository: see `crates/makebook/tests/reference_fonts.rs`) as the
//! builder's own reader does.

use std::path::{Path, PathBuf};

use makebook_reader_core::Book;
use makebook_reader_core::text::Text;

fn books(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            books(&p, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("gba")) {
            out.push(p);
        }
    }
}

#[test]
fn reads_every_line_like_the_builder() {
    let root = std::env::var_os("MAKEBOOK_REFERENCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../reference"));
    let mut paths = Vec::new();
    books(&root, &mut paths);
    let mut text = Box::new(Text::new());
    let mut checked = 0;
    for p in &paths {
        let rom = std::fs::read(p).unwrap();
        // Books the builder can't read (GB books named .gba, broken blocks)
        // aren't the reader's test.
        let Ok(expected) = makebook::gba::Book::new(&rom).and_then(|b| b.lines()) else { continue };
        let book = Book::new(&rom);
        text.forget();
        assert_eq!(book.line_count() as usize, expected.len(), "{}", p.display());
        // In order, then jumping around, as a reader does.
        let order = (0..expected.len()).chain((0..expected.len()).rev().step_by(7));
        for n in order {
            assert_eq!(text.line(&book, n as u32), expected[n].as_slice(), "{} line {n}", p.display());
        }
        checked += 1;
    }
    eprintln!("{checked} of {} books checked", paths.len());
}
