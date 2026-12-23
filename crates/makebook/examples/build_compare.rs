//! Debug helper: rebuild a Makebook book from its source and compare.
//! usage: build_compare TEMPLATE FONT SOURCE.txt ORIGINAL.gba
use makebook::gba::{build, Book};
use makebook::Font;
use std::path::Path;

fn pascal(r: &[u8], at: usize) -> String {
    r[at + 1..at + 1 + r[at] as usize].iter().map(|&b| b as char).collect()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let template = std::fs::read(&a[1]).unwrap();
    let font = Font::parse(&std::fs::read(&a[2]).unwrap()).unwrap();
    let source = makebook::codepage::decode_source(&std::fs::read(&a[3]).unwrap());
    let orig = std::fs::read(&a[4]).unwrap();
    let name_end = orig[0x100a0..0x100c0].iter().position(|&b| b == 0).unwrap_or(0);
    let opts = build::Options {
        cart_title: String::from_utf8_lossy(&orig[0xA0..0xB2]).trim_end().to_owned(),
        newlines_per_paragraph: std::env::var("NPP").map_or(2, |v| v.parse().unwrap()),
        title: pascal(&orig, 0x10100),
        author: pascal(&orig, 0x10200),
        user_name: String::from_utf8_lossy(&orig[0x100a0..0x100a0 + name_end]).into_owned(),
        pad_to_power_of_two: orig.len().is_power_of_two(),
        base_dir: Path::new(&a[3]).parent().unwrap().to_owned(),
        ..Default::default()
    };
    let built = build::build(&template, &font, &source, &opts).unwrap();
    let theirs = Book::new(&orig).unwrap().lines().unwrap();
    if std::env::var_os("DUMP").is_some() {
        for (i, l) in built.lines.iter().enumerate() {
            println!("{i:5} {:02x?}", l);
        }
    }
    if let Some(out) = std::env::var_os("OUT") {
        std::fs::write(out, &built.rom).unwrap();
    }
    let mut shown = 0;
    for (i, (x, y)) in built.lines.iter().zip(&theirs).enumerate() {
        if x != y && shown < 6 {
            shown += 1;
            println!("line {i} differs:\n  ours:   {:?}\n  theirs: {:?}", String::from_utf8_lossy(x), String::from_utf8_lossy(y));
        }
    }
    println!("lines: ours {} theirs {}; {} differing shown", built.lines.len(), theirs.len(), shown);
    let rom = &built.rom;
    println!("rom size: ours {:#x} theirs {:#x}", rom.len(), orig.len());
    let mut regions = Vec::<(usize, usize)>::new();
    for i in 0..rom.len().min(orig.len()) {
        if rom[i] != orig[i] {
            match regions.last_mut() {
                Some(r) if i - r.1 <= 8 => r.1 = i,
                _ => regions.push((i, i)),
            }
        }
    }
    println!("{} differing regions", regions.len());
    for (s, e) in regions.iter().take(12) {
        println!("  {s:#07x}-{e:#07x}  ours {:02x?}  theirs {:02x?}", &rom[*s..(*e + 1).min(*s + 16)], &orig[*s..(*e + 1).min(*s + 16)]);
    }
}
