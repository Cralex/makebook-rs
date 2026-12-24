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
    // A right-to-left book (Hebrew or Arabic text) starts every text line
    // with `01 x`: then try both code pages too. So does an LTR book whose
    // lines are all indented, so try LTR first.
    let orig = std::fs::read(book).map_err(|e| e.to_string())?;
    let lines = Book::new(&orig).and_then(|b| b.lines()).map_err(|e| format!("not a 4.92 GB book: {e}"))?;
    let rtl = lines.len() > 2 && lines[2..].iter().all(|(_, l)| l.first() == Some(&0x01));
    let code_pages: &[Option<u16>] = if rtl { &[None, Some(1255), Some(1256)] } else { &[None] };
    let mut first_err = None;
    for &cp in code_pages {
        for npp in [2, 1] {
            match rebuild_with(template, fonts, source, book, npp, cp) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    let retry = e.starts_with("line ") || e.contains(" lines, ");
                    first_err.get_or_insert(e);
                    if !retry {
                        break;
                    }
                }
            }
        }
    }
    Err(first_err.unwrap())
}

fn rebuild_with(
    template: &[u8],
    fonts: &[(u8, Font)],
    source: &Path,
    book: &Path,
    npp: usize,
    code_page: Option<u16>,
) -> Result<(), String> {
    let orig = std::fs::read(book).map_err(|e| e.to_string())?;
    let theirs = Book::new(&orig).map_err(|e| format!("not a 4.92 GB book: {e}"))?;
    let font = &fonts.iter().find(|(h, _)| *h == orig[0x151]).ok_or("no font of that height")?.1;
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
    let fonts: Vec<(u8, Font)> = ["Font_8.gbf", "Font_12.gbf", "Font_16.gbf"]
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
