//! Rebuild GB books from their source text and compare with the books
//! Makebook 4.92b made. Needs `reference/makebook-4.92b/` (for `book.gb` and
//! the fonts); rebuilds every `NAME.gb` + `NAME.txt` pair under
//! `reference/`. The rest of each text bank after its last sector holds
//! whatever Makebook's buffer had in it (see `docs/formats.md`), so that is
//! copied from the original before comparing.

use std::path::{Path, PathBuf};

use makebook::gb::{self, Book, BANK};
use makebook::Font;

fn root() -> PathBuf {
    std::env::var_os("MAKEBOOK_REFERENCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../reference"))
}

/// A title row: `80 nn` is glyph `nn`.
fn row(b: &[u8], glyphs: &[char]) -> String {
    let mut s = String::new();
    let mut k = 0;
    while k < b.len() {
        if b[k] == 0x80 {
            s.push(glyphs.get(usize::from(b[k + 1])).copied().unwrap_or('?'));
            k += 2;
        } else {
            s.push(char::from(b[k]));
            k += 1;
        }
    }
    s
}

/// Rebuild with two newlines a paragraph, Makebook's default, then with one
/// ("Reduce Sequence of NewLines" unchecked) if the lines differ.
fn rebuild(template: &[u8], fonts: &[(u8, Font)], source: &Path, book: &Path) -> Result<(), String> {
    // Settings the book doesn't record: the font (of the book's height), the
    // code page and newlines a paragraph. Report the difference found
    // furthest into the book.
    let orig = std::fs::read(book).map_err(|e| e.to_string())?;
    Book::new(&orig).and_then(|b| b.lines()).map_err(|e| format!("not a 4.92 GB book: {e}"))?;
    let mut best: Option<String> = None;
    for cp in code_pages(source) {
        for (_, font) in fonts.iter().filter(|(h, _)| *h == orig[0x151]) {
            for npp in [2, 1] {
                match rebuild_with(template, font, source, book, npp, cp) {
                    Ok(()) => return Ok(()),
                    Err(e) => {
                        let retry = e.starts_with("line ") || e.contains(" lines, ");
                        best = Some(match best { Some(b) => furthest(b, e), None => e });
                        if !retry {
                            break;
                        }
                    }
                }
            }
        }
    }
    Err(best.unwrap_or_else(|| "no font of the book's height".into()))
}

/// Code pages to try for a source: as UTF-8 or 1252 first, then the
/// right-to-left and CJK pages (an ASCII text can be built with any of
/// them, with different results).
fn code_pages(_source: &Path) -> [Option<u16>; 7] {
    [None, Some(1255), Some(1256), Some(932), Some(936), Some(949), Some(950)]
}

/// The indent the book was made with: the x of its first `01 x` line, for
/// a left-to-right book (Makebook's default depends on the font selected
/// when the text was opened, which needn't be the book's).
fn book_indent<'a>(mut lines: impl Iterator<Item = &'a [u8]>, code_page: Option<u16>) -> Option<u8> {
    if code_page.is_some_and(makebook::codepage::is_right_to_left) {
        return None;
    }
    lines.find_map(|l| if l.first() == Some(&0x01) && l.get(1).is_some_and(|&x| x > 0) { l.get(1).copied() } else { None })
}

/// Of two differences, the one found further into the book: past every
/// line (a byte, size or table difference), or at a later line.
fn furthest(a: String, b: String) -> String {
    let rank = |e: &str| match e.strip_prefix("line ").and_then(|r| r.split(' ').next()?.parse::<usize>().ok()) {
        Some(n) => n,
        None if e.starts_with("byte ") || e.starts_with("size ") || e.contains("differ") => usize::MAX,
        None => 0,
    };
    if rank(&b) > rank(&a) { b } else { a }
}

fn rebuild_with(
    template: &[u8],
    font: &Font,
    source: &Path,
    book: &Path,
    npp: usize,
    code_page: Option<u16>,
) -> Result<(), String> {
    let orig = std::fs::read(book).map_err(|e| e.to_string())?;
    let theirs = Book::new(&orig).map_err(|e| format!("not a 4.92 GB book: {e}"))?;
    let raw = std::fs::read(source).unwrap();
    let text = match code_page {
        Some(cp) => makebook::codepage::decode(&raw, cp).unwrap(),
        None => makebook::codepage::decode_source(&raw),
    };
    let lines = theirs.lines().map_err(|e| e.to_string())?;
    let mut opts = gb::Options {
        cart_title: String::from_utf8_lossy(&orig[0x134..0x143]).trim_end_matches('\0').to_owned(),
        base_dir: source.parent().unwrap().to_owned(),
        newlines_per_paragraph: npp,
        code_page: code_page.unwrap_or(1252),
        indent: book_indent(lines.iter().map(|(_, l)| &l[..]), code_page).unwrap_or_else(|| makebook::codepage::default_indent(code_page.unwrap_or(1252), font.height)),
        ..Default::default()
    };
    let first = gb::build(template, font, &text, &opts).map_err(|e| e.to_string())?;
    opts.title1 = row(&lines[0].1, &first.glyphs);
    opts.title2 = row(&lines[1].1, &first.glyphs);
    let built = gb::build(template, font, &text, &opts).map_err(|e| e.to_string())?;
    let ours = Book::new(&built.rom).unwrap();
    let our_lines = ours.lines().unwrap();
    if let Some(i) = (0..lines.len().min(our_lines.len())).find(|&i| lines[i] != our_lines[i]) {
        return Err(format!("line {i} differs"));
    }
    if lines.len() != our_lines.len() {
        return Err(format!("{} lines, Makebook {}", our_lines.len(), lines.len()));
    }
    let banks = ours.banks().unwrap();
    if banks != theirs.banks().unwrap() {
        return Err("sector tables differ".into());
    }
    if built.rom.len() != orig.len() {
        return Err(format!("{} bytes, Makebook {}", built.rom.len(), orig.len()));
    }
    let mut rom = built.rom.clone();
    for (bank, recs) in &banks {
        if let Some(last) = recs.last() {
            let end = bank * BANK + usize::from(last.offset) + usize::from(last.length);
            rom[end..(bank + 1) * BANK].copy_from_slice(&orig[end..(bank + 1) * BANK]);
        }
    }
    // The cartridge title is in the header checksum: compare it apart.
    if rom[0x134..0x143] != orig[0x134..0x143] {
        return Err("cartridge title differs".into());
    }
    let sum = rom.iter().enumerate().filter(|(i, _)| !(0x14E..0x150).contains(i)).fold(0u16, |a, (_, &b)| a.wrapping_add(u16::from(b)));
    rom[0x14E..0x150].copy_from_slice(&sum.to_be_bytes());
    match (0..rom.len()).find(|&i| rom[i] != orig[i]) {
        None => Ok(()),
        Some(i) => Err(format!("byte {i:#x} differs")),
    }
}

#[test]
#[cfg_attr(debug_assertions, ignore = "slow; run with cargo test --release")]
fn rebuild_gb_corpus() {
    let dist = root().join("makebook-4.92b");
    let Ok(template) = std::fs::read(dist.join("book.gb")) else { return };
    let fonts: Vec<(u8, Font)> = ["Font_8.gbf", "Font_12.gbf", "Font_16.gbf", "F_Trd_Ch12.gbf"]
        .iter()
        .filter_map(|f| Font::parse(&std::fs::read(dist.join(f)).ok()?).ok())
        .map(|f| (f.height, f))
        .collect();
    let mut pairs = Vec::new();
    let mut dirs = vec![root()];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                if p != dist {
                    dirs.push(p);
                }
            } else if p.extension().is_some_and(|x| x == "gb") && p.with_extension("txt").exists() {
                pairs.push(p);
            }
        }
    }
    pairs.sort();
    let (mut ok, mut tried) = (0, 0);
    let mut report = Vec::new();
    let mut skipped = Vec::new();
    for book in &pairs {
        let name = book.strip_prefix(root()).unwrap_or(book).display().to_string();
        match rebuild(&template, &fonts, &book.with_extension("txt"), book) {
            Ok(()) => ok += 1,
            // Books from older Makebooks (2.3b) are another format.
            Err(e) if e.starts_with("not a 4.92") => {
                skipped.push(name);
                continue;
            }
            Err(e) => report.push(format!("{name}: {e}")),
        }
        tried += 1;
    }
    eprintln!("rebuilt {ok}/{tried} GB books (skipped, older format: {})", skipped.join(", "));
    for r in &report {
        eprintln!("  {r}");
    }
}
