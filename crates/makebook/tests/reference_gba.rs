//! Reads text from the Makebook 4.92b sample GBA books (not in the
//! repository; see `reference_fonts.rs`).

use std::path::PathBuf;

use makebook::gba::Book;

fn reference(rel: &str) -> Option<Vec<u8>> {
    let root = std::env::var_os("MAKEBOOK_REFERENCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../reference"));
    std::fs::read(root.join(rel)).map_err(|_| eprintln!("skipping: {rel} not found")).ok()
}

/// Plain ASCII of a line, dropping engine escapes (`01 xx`, `80 nn`).
fn ascii(line: &[u8]) -> String {
    let mut s = String::new();
    let mut i = 0;
    while i < line.len() {
        match line[i] {
            0x01 | 0x80 => i += 2,
            b => {
                s.push(char::from(b));
                i += 1;
            }
        }
    }
    s
}

#[test]
fn fontchars_text() {
    let Some(rom) = reference("makebook-4.92b/samples/fontchars.gba") else { return };
    let lines = Book::new(&rom).unwrap().lines().unwrap();
    assert_eq!(lines.len(), 11);
    assert_eq!(lines[1], b"\x01\r");
    assert_eq!(ascii(&lines[0]), "!\"#$%& '()*+,-./0123456789:;<=>? ");
    assert_eq!(ascii(&lines[2]), "@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcd ");
}

#[test]
fn pictest_text_matches_source() {
    let Some(rom) = reference("makebook-4.92b/test/picTest.gba") else { return };
    let Some(src) = reference("makebook-4.92b/test/picTest.txt") else { return };
    let lines = Book::new(&rom).unwrap().lines().unwrap();
    assert_eq!(lines.len(), 30);
    // The wrapped lines, joined, are the source text with newlines as
    // spaces and the cp1252 apostrophe (0x92) as glyph 0. A line that
    // wrapped at a space does not store that space.
    let text: String = lines[..21]
        .iter()
        .map(|l| {
            let s = ascii(l);
            if s.is_empty() || s.ends_with(' ') { s } else { s + " " }
        })
        .collect();
    let expected: String = String::from_utf8_lossy(&src)
        .replace("\r\n", " ")
        .replace('\u{FFFD}', "")
        .split("~b{")
        .next()
        .unwrap()
        .to_owned();
    assert_eq!(text.trim_end(), expected.trim_end());
    // An 8-line picture follows: command 0x28, picture 0, strip n.
    for (n, l) in lines[21..29].iter().enumerate() {
        assert_eq!(l, &[0x01, 0x28, 0x03, 0x00, 0x00, n as u8]);
    }
}

/// Every `.gba` book under `reference/` (the 4.92b samples and any of your
/// own books in subfolders).
fn all_books() -> Vec<PathBuf> {
    let root = std::env::var_os("MAKEBOOK_REFERENCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../reference"));
    let mut out = Vec::new();
    let mut dirs = vec![root];
    while let Some(d) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "gba") && !p.ends_with("book.gba") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// Recompress every text block and compare with Makebook's bytes. Too slow
/// for debug builds with a large corpus, so it runs only with
/// `cargo test --release`.
#[test]
#[cfg_attr(debug_assertions, ignore = "slow; run with cargo test --release")]
fn recompression_matches_makebook() {
    use makebook::gba::compress::{compress, decompress};
    let mut total = (0, 0);
    let mut failures = Vec::new();
    for path in all_books() {
        let rom = std::fs::read(&path).unwrap();
        let Ok(book) = Book::new(&rom) else { continue };
        let Ok(blocks) = book.blocks() else { continue };
        let (mut same, mut n) = (0, 0);
        for b in blocks.iter().filter(|b| b.compressed()) {
            let raw = book.block_data(b).unwrap();
            let Ok(text) = decompress(raw) else { continue }; // known-bad blocks
            n += 1;
            if compress(&text) == raw {
                same += 1;
            }
        }
        total.0 += same;
        total.1 += n;
        if same != n {
            failures.push(format!("{}: {same}/{n}", path.display()));
        }
    }
    eprintln!("recompressed {}/{} blocks identically", total.0, total.1);
    // Makebook 4.92b's match finder is faulty on very repetitive text (see
    // docs/formats.md). Besides blocks that don't decode at all, it makes
    // valid but different choices in one block of the KJV Bible book, and
    // in the picture tests that Makebook broke this way (they decode, but
    // to the wrong text).
    failures.retain(|f| !f.ends_with("kjvBible.gba: 1120/1121") && !f.contains("/NOT working/"));
    assert!(failures.is_empty(), "blocks that differ:\n{}", failures.join("\n"));
}
