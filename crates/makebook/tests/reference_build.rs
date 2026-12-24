//! Rebuild books from their source text and compare with the books
//! Makebook 4.92b made, byte for byte. Needs the original distribution in
//! `reference/makebook-4.92b/` (for `book.gba` and `Font_12.gbf`); also
//! rebuilds any `NAME.gba` + `NAME.txt` pairs found elsewhere under
//! `reference/`. Registration fields are not compared.

use std::path::{Path, PathBuf};

use makebook::gba::{build, Book};
use makebook::{codepage, Font, Writing};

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
/// whether the detected reading of the source did it, or a description of
/// the first difference.
fn rebuild(template: &[u8], fonts: &[&Font], source: &Path, book: &Path) -> Result<bool, String> {
    // Settings the book doesn't record: the font (of the book's height),
    // the encoding and writing, and the newlines that end a paragraph.
    // Report the difference found furthest into the book.
    let mut best: Option<String> = None;
    for (text, writing, detected) in readings(source) {
        for font in fonts {
            for npp in [2, 1] {
                match rebuild_with(template, font, source, book, npp, &text, writing, detected) {
                    Ok(()) => return Ok(detected),
                    Err(e) => best = Some(match best { Some(b) => furthest(b, e), None => e }),
                }
            }
        }
    }
    Err(best.unwrap_or_else(|| "no font of the book's height".into()))
}

/// Ways to read a source, each a text and a writing: first as detected
/// (the encoding guessed and the writing chosen from the text), then as
/// UTF-8 or 1252, then in each code page that changes the layout (an
/// ASCII text can be built with any of them, with different results). The
/// flag marks the detected reading, which is laid out with the writing
/// chosen paragraph by paragraph, as the command line does.
fn readings(source: &Path) -> Vec<(String, Writing, bool)> {
    let raw = std::fs::read(source).unwrap();
    let (text, _) = codepage::decode_auto(&raw);
    let writing = Writing::detect(&text);
    let mut out = vec![(text, writing, true), (codepage::decode_source(&raw), Writing::Western, false)];
    for cp in [1255, 1256, 932, 936, 949, 950] {
        out.push((codepage::decode(&raw, cp).unwrap(), Writing::from_code_page(cp), false));
    }
    out
}

/// The indent the book was made with: the x of its first `01 x` line, for
/// a left-to-right book (Makebook's default depends on the font selected
/// when the text was opened, which needn't be the book's).
fn book_indent<'a>(mut lines: impl Iterator<Item = &'a [u8]>, writing: Writing) -> Option<u8> {
    if writing.right_to_left() {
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

#[allow(clippy::too_many_arguments)]
fn rebuild_with(
    template: &[u8],
    font: &Font,
    source: &Path,
    book: &Path,
    npp: usize,
    text: &str,
    writing: Writing,
    mixed_writing: bool,
) -> Result<(), String> {
    let orig = std::fs::read(book).unwrap();
    let name = &orig[0x100A0..0x100C0];
    let name_len = name.iter().position(|&b| b == 0).unwrap_or(0);
    // A book whose text Makebook's compressor garbled (see
    // `compress::build_tree`) can't be read back: compare its bytes only.
    let theirs = match Book::new(&orig).and_then(|b| b.lines()) {
        Ok(lines) => Some(lines),
        Err(makebook::Error::Format(e)) if e.contains("refers before its start") => None,
        Err(e) => return Err(e.to_string()),
    };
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
        writing,
        typesetting: makebook::Typesetting { mixed_writing, ..Default::default() },
        indent: book_indent(theirs.iter().flatten().map(|l| &l[..]), writing).unwrap_or_else(|| writing.default_indent(font.height)),
        instruments: std::fs::read(root().join("makebook-4.92b/midiinst.dat")).ok(),
        keep_unreadable_blocks: true,
        newlines_per_paragraph: npp,
        ..Default::default()
    };
    let mut built = build::build(template, font, text, &opts).map_err(|e| e.to_string())?;
    // Titles use the book's glyph numbers: decode them with the glyphs of a
    // first build.
    if orig[0x10100..0x10300].contains(&0x80) {
        opts.title = label(&orig, 0x10100, &built.glyphs);
        opts.author = label(&orig, 0x10200, &built.glyphs);
        built = build::build(template, font, text, &opts).map_err(|e| e.to_string())?;
    }
    let theirs = theirs.unwrap_or_else(|| built.lines.clone());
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
    let differs = |rom: &[u8]| (0..orig.len()).find(|&i| rom.get(i) != Some(&orig[i]) && !registration(i));
    let Some(i) = differs(&built.rom) else { return Ok(()) };
    // The book may have been made with "Compress text" unchecked.
    opts.compress_text = false;
    let plain = build::build(template, font, text, &opts).map_err(|e| e.to_string())?;
    match differs(&plain.rom) {
        Some(_) => Err(format!("byte {i:#x} differs")),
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
        rebuild(&template, &[&font], &dist.join(src), &dist.join(book)).unwrap_or_else(|e| panic!("{book}: {e}"));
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
    let fonts: Vec<Font> = ["Font_12.gbf", "Font_8.gbf", "Font_16.gbf", "F_Trd_Ch12.gbf"]
        .iter()
        .filter_map(|f| Font::parse(&std::fs::read(dist.join(f)).ok()?).ok())
        .collect();
    if fonts.is_empty() {
        return;
    }
    let fonts_for = |book: &Path| -> Vec<&Font> {
        let height = std::fs::read(book).ok().and_then(|d| d.get(0x10008).copied());
        let same: Vec<&Font> = fonts.iter().filter(|f| Some(f.height) == height).collect();
        if same.is_empty() { vec![&fonts[0]] } else { same }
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
    let mut undetected = Vec::new();
    let mut ok = 0;
    for book in &pairs {
        let name = book.strip_prefix(root()).unwrap_or(book).display();
        match rebuild(&template, &fonts_for(book), &book.with_extension("txt"), book) {
            Ok(detected) => {
                ok += 1;
                if !detected {
                    undetected.push(name.to_string());
                }
            }
            Err(e) => report.push(format!("{name}: {e}")),
        }
    }
    eprintln!("rebuilt {ok}/{} books byte for byte", pairs.len());
    for r in &report {
        eprintln!("  {r}");
    }
    eprintln!("{} of them with the detected encoding and writing; the others:", ok - undetected.len());
    for u in &undetected {
        eprintln!("  {u}");
    }
    // Known, explained differences are listed in docs/formats.md; this test
    // reports rather than fails so new samples can be examined.
}
