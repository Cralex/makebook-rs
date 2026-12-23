//! Debug helper: rebuild a Makebook GB book from its source and compare.
//! usage: gb_compare TEMPLATE FONT SOURCE.txt ORIGINAL.gb
use makebook::gb::{self, Book};
use makebook::Font;

fn show(l: &[u8]) -> String {
    l.iter().map(|&b| if (0x20..0x7F).contains(&b) { char::from(b).to_string() } else { format!("{{{b:02x}}}") }).collect()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let template = std::fs::read(&a[1]).unwrap();
    let font = Font::parse(&std::fs::read(&a[2]).unwrap()).unwrap();
    let source = makebook::codepage::decode_source(&std::fs::read(&a[3]).unwrap());
    let orig = std::fs::read(&a[4]).unwrap();
    let book = Book::new(&orig).unwrap();
    let theirs = book.lines().unwrap();
    // Title rows: `80 nn` is the book's glyph nn, known after a first build.
    let row = |i: usize, glyphs: &[char]| -> String {
        let b = &theirs[i].1;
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
    };
    let mut opts = gb::Options {
        cart_title: String::from_utf8_lossy(&orig[0x134..0x143]).trim_end_matches('\0').to_owned(),
        title1: row(0, &[]),
        title2: row(1, &[]),
        newlines_per_paragraph: std::env::var("NPP").map_or(2, |v| v.parse().unwrap()),
        base_dir: std::path::Path::new(&a[3]).parent().unwrap().to_owned(),
        ..Default::default()
    };
    let first = gb::build(&template, &font, &source, &opts).unwrap();
    opts.title1 = row(0, &first.glyphs);
    opts.title2 = row(1, &first.glyphs);
    let built = gb::build(&template, &font, &source, &opts).unwrap();
    for w in &built.warnings {
        println!("warning: {w}");
    }
    let ours = Book::new(&built.rom).unwrap();
    let ol = ours.lines().unwrap();
    let mut shown = 0;
    for (i, (x, y)) in ol.iter().zip(&theirs).enumerate() {
        if x.1 != y.1 && shown < 8 {
            shown += 1;
            println!("line {i} differs:\n  ours:   {}\n  theirs: {}", show(&x.1), show(&y.1));
        }
    }
    println!("lines: ours {} theirs {}", ol.len(), theirs.len());
    if shown == 0 {
        let (ob, tb) = (ours.banks().unwrap(), book.banks().unwrap());
        for ((b1, r1), (b2, r2)) in ob.iter().zip(&tb) {
            if b1 != b2 || r1 != r2 {
                println!("bank {b1:#x}/{b2:#x} records differ:\n  ours   {r1:?}\n  theirs {r2:?}");
                break;
            }
        }
        println!("banks: ours {} theirs {}; sizes {} {}", ob.len(), tb.len(), built.rom.len(), orig.len());
        let diffs: Vec<usize> = (0..built.rom.len().min(orig.len())).filter(|&i| built.rom[i] != orig[i]).collect();
        println!("{} bytes differ; first: {:x?}", diffs.len(), &diffs[..diffs.len().min(12)]);
    }
    if let Some(out) = std::env::var_os("OUT") {
        std::fs::write(out, &built.rom).unwrap();
    }
}
