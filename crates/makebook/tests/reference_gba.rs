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
