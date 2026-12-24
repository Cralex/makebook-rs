//! Rebuild books from their source text and compare with the books
//! Makebook 4.92b made, byte for byte. Needs the original distribution in
//! `reference/makebook-4.92b/` (for `book.gba` and `Font_12.gbf`); also
//! rebuilds any `NAME.gba` + `NAME.txt` pairs found elsewhere under
//! `reference/`. Registration fields are not compared.

use std::path::{Path, PathBuf};

use makebook::gba::{build, Book};
use makebook::Font;

fn root() -> PathBuf {
    std::env::var_os("MAKEBOOK_REFERENCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../reference"))
}

/// A length-prefixed title string; `80 nn` is glyph `nn` (dropped if not
/// in `glyphs`).
fn label(r: &[u8], at: usize, glyphs: &[char]) -> String {
    let mut out = String::new();
    let mut bytes = r[at + 1..at + 1 + usize::from(r[at])].iter();
    while let Some(&b) = bytes.next() {
        if b == 0x80 {
            out.extend(bytes.next().and_then(|&n| glyphs.get(usize::from(n))));
        } else {
            out.push(char::from(b));
        }
    }
    out
}

/// Rebuild `book` from `source` with the settings recorded in it. Returns
/// a description of the first difference, if any.
fn rebuild(template: &[u8], font: &Font, source: &Path, book: &Path) -> Result<(), String> {
    let orig = std::fs::read(book).unwrap();
    // A right-to-left book (Hebrew or Arabic text) starts every line with
    // `01 x`: then try both code pages too. So does an LTR book whose lines
    // are all indented, so try LTR first.
    let lines = Book::new(&orig).and_then(|b| b.lines()).map_err(|e| e.to_string())?;
    let ltr = rebuild_with(template, font, source, book, None);
    if ltr.is_err() && !lines.is_empty() && lines.iter().all(|l| l.first() == Some(&0x01)) {
        // On failure, report the right-to-left difference if some line is
        // right-aligned: `01 x` with x past the indent.
        let rtl = lines.iter().any(|l| l.get(1).is_some_and(|&x| x > 0x0D));
        return rebuild_with(template, font, source, book, Some(1255))
            .or_else(|_| rebuild_with(template, font, source, book, Some(1256)))
            .or_else(|e| if rtl { Err(e) } else { ltr });
    }
    ltr
}

fn rebuild_with(template: &[u8], font: &Font, source: &Path, book: &Path, code_page: Option<u16>) -> Result<(), String> {
    let orig = std::fs::read(book).unwrap();
    let name = &orig[0x100A0..0x100C0];
    let name_len = name.iter().position(|&b| b == 0).unwrap_or(0);
    let theirs = Book::new(&orig).and_then(|b| b.lines()).map_err(|e| e.to_string())?;
    // Anything after the first −1 in the `~c` line and volume tables is left
    // over from earlier books in Makebook's session; copy it.
    let field = |o: usize| u32::from_le_bytes(orig[0x10000 + o..0x10004 + o].try_into().unwrap()) as usize;
    let tail = |from: usize, to: usize| {
        let (from, to) = (field(from) - 0x0800_0000, field(to) - 0x0800_0000);
        let end = (from..to).step_by(4).find(|&i| orig[i..i + 4] == [0xFF; 4]).map_or(to, |i| i + 4);
        orig[end..to].to_vec()
    };
    let mut opts = build::Options {
        heading_table_tail: tail(0x48, 0x4C),
        volume_table_tail: tail(0x4C, 0x34),
        cart_title: String::from_utf8_lossy(&orig[0xA0..0xB2]).trim_end().to_owned(),
        title: label(&orig, 0x10100, &[]),
        author: label(&orig, 0x10200, &[]),
        user_name: String::from_utf8_lossy(&name[..name_len]).into_owned(),
        pad_to_power_of_two: orig.len().is_power_of_two(),
        base_dir: source.parent().unwrap().to_owned(),
        code_page: code_page.unwrap_or(1252),
        instruments: std::fs::read(root().join("makebook-4.92b/midiinst.dat")).ok(),
        ..Default::default()
    };
    let raw = std::fs::read(source).unwrap();
    let text = match code_page {
        Some(cp) => makebook::codepage::decode(&raw, cp).unwrap(),
        None => makebook::codepage::decode_source(&raw),
    };
    let mut built = build::build(template, font, &text, &opts).map_err(|e| e.to_string())?;
    // Titles use the book's glyph numbers: decode them with the glyphs of a
    // first build.
    if orig[0x10100..0x10300].contains(&0x80) {
        opts.title = label(&orig, 0x10100, &built.glyphs);
        opts.author = label(&orig, 0x10200, &built.glyphs);
        built = build::build(template, font, &text, &opts).map_err(|e| e.to_string())?;
    }
    if let Some(n) = built.lines.iter().zip(&theirs).position(|(a, b)| a != b) {
        if std::env::var_os("MB_DEBUG").is_some() { eprintln!("{}:{n}\nours   {:02x?}\ntheirs {:02x?}", book.display(), built.lines[n], theirs[n]); }
        return Err(format!("line {n} differs"));
    }
    if built.lines.len() != theirs.len() {
        return Err(format!("{} lines, Makebook made {}", built.lines.len(), theirs.len()));
    }
    if built.rom.len() != orig.len() {
        return Err(format!("size {:#x}, Makebook's is {:#x}", built.rom.len(), orig.len()));
    }
    let registration = |i: usize| (0x10004..0x10008).contains(&i) || (0x1006C..0x1007C).contains(&i);
    match (0..orig.len()).find(|&i| built.rom[i] != orig[i] && !registration(i)) {
        Some(i) => Err(format!("byte {i:#x} differs")),
        None => Ok(()),
    }
}

#[test]
fn rebuild_samples_byte_for_byte() {
    let dist = root().join("makebook-4.92b");
    let (Ok(template), Ok(font)) = (std::fs::read(dist.join("book.gba")), std::fs::read(dist.join("Font_12.gbf")))
    else {
        eprintln!("skipping: original Makebook 4.92b not in reference/");
        return;
    };
    let font = Font::parse(&font).unwrap();
    for (src, book) in [("samples/fontchars.txt", "samples/fontchars.gba"), ("test/picTest.txt", "test/picTest.gba")] {
        rebuild(&template, &font, &dist.join(src), &dist.join(book)).unwrap_or_else(|e| panic!("{book}: {e}"));
    }
}

/// Every `NAME.txt` next to a `NAME.gba` under reference/ (your own books).
/// Slow with a large corpus, so release builds only.
#[test]
#[cfg_attr(debug_assertions, ignore = "slow; run with cargo test --release")]
fn rebuild_corpus() {
    let dist = root().join("makebook-4.92b");
    let Ok(template) = std::fs::read(dist.join("book.gba")) else { return };
    // The font with the book's line height (field +0x08); Font_12 if none.
    let fonts: Vec<Font> = ["Font_12.gbf", "Font_8.gbf", "Font_16.gbf"]
        .iter()
        .filter_map(|f| Font::parse(&std::fs::read(dist.join(f)).ok()?).ok())
        .collect();
    if fonts.is_empty() {
        return;
    }
    let font_for = |book: &Path| -> &Font {
        let height = std::fs::read(book).ok().and_then(|d| d.get(0x10008).copied());
        fonts.iter().find(|f| Some(f.height) == height).unwrap_or(&fonts[0])
    };
    let mut pairs = Vec::new();
    let mut dirs = vec![root()];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                if p != dist {
                    dirs.push(p);
                }
            } else if p.extension().is_some_and(|x| x == "gba") && p.with_extension("txt").exists() {
                pairs.push(p);
            }
        }
    }
    pairs.sort();
    let mut report = Vec::new();
    let mut ok = 0;
    for book in &pairs {
        match rebuild(&template, font_for(book), &book.with_extension("txt"), book) {
            Ok(()) => ok += 1,
            Err(e) => report.push(format!("{}: {e}", book.strip_prefix(root()).unwrap_or(book).display())),
        }
    }
    eprintln!("rebuilt {ok}/{} books byte for byte", pairs.len());
    for r in &report {
        eprintln!("  {r}");
    }
    // Known, explained differences are listed in docs/formats.md; this test
    // reports rather than fails so new samples can be examined.
}
