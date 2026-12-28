//! Books with more than 256 glyphs beyond ASCII, which this project's
//! readers take as codes `80 nn` to `8F nn` (glyph 256 × p + nn).

use makebook::font::GLYPH_LEN;
use makebook::{gb, gba, Font};
use makebook_reader_core::book::Book as GbaBook;
use makebook_reader_core::draw::{items, Item};

const COUNT: u32 = 600;

/// ASCII, and COUNT characters from U+4E00, each drawn differently.
fn font() -> Font {
    let mut font = Font::new("test", 12);
    for g in font.glyphs.iter_mut().skip(0x20).take(0x60) {
        g.width = 6;
        g.rows[2] = 0xF800;
    }
    for k in 0..COUNT {
        let g = &mut font.glyphs[0x4E00 + k as usize];
        g.width = 3 + (k % 7) as u8;
        g.rows[1] = 0x8000 | k as u16;
        g.rows[3] = 0x4000 | (k as u16) << 2;
    }
    font
}

fn han(k: u32) -> char {
    char::from_u32(0x4E00 + k).unwrap()
}

/// Every character once, ten to a word.
fn text() -> String {
    let chars: Vec<char> = (0..COUNT).map(han).collect();
    chars.chunks(10).map(|w| w.iter().collect::<String>()).collect::<Vec<_>>().join(" ") + "\n"
}

/// The glyph numbers beyond ASCII in a line.
fn codes(line: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < line.len() {
        match line[i] {
            p @ 0x80..=0x8F => {
                out.push(usize::from(p & 0x0F) * 256 + usize::from(line[i + 1]));
                i += 2;
            }
            0x01 => i += 2,
            _ => i += 1,
        }
    }
    out
}

#[test]
fn the_gb_reader_takes_4096_glyphs_in_pages() {
    let font = font();
    let built = gb::build(gb::READER, &font, &text(), &gb::Options::default()).unwrap();
    assert_eq!(built.glyph_limit, 4096);
    assert_eq!(built.glyphs.len(), COUNT as usize);
    let used: Vec<usize> = built.lines.iter().flat_map(|l| codes(l)).collect();
    assert_eq!(used, (0..COUNT as usize).collect::<Vec<_>>(), "numbered in order, `8p nn` past 255");

    // Page 0 is ASCII; glyph n is glyph n % 256 of page n / 256 + 1, each a
    // bank after the glyph bank.
    let rom = &built.rom;
    let first = u16::from_le_bytes([rom[0x155], rom[0x156]]) as usize;
    for n in [0usize, 255, 256, 599] {
        let c = built.glyphs[n];
        let record: [u8; GLYPH_LEN] = font.glyph(c).unwrap().record();
        let bank = &rom[(first + n / 256 + 1) * gb::BANK..][..gb::BANK];
        let e = n % 256;
        assert_eq!(&bank[e * 32..e * 32 + 32], &record[1..], "glyph {n}'s rows");
        assert_eq!(bank[0x2000 + e], record[0], "glyph {n}'s advance");
        assert_eq!((bank[0x2100 + e], bank[0x2200 + e]), (3, 1), "glyph {n}: rows 1 to 3 have pixels");
        assert_eq!(bank[0x2300 + e], record[3] | record[7], "glyph {n}'s left bytes ORed");
        assert_eq!(bank[0x2400 + e], record[4] | record[8], "glyph {n}'s right bytes ORed");
    }
    let ascii = &rom[first * gb::BANK..][..gb::BANK];
    assert_eq!(ascii[0x2000 + usize::from(b'A')], 6);
    assert_eq!(ascii[0x2200 + usize::from(b'A')], 2);
}

#[test]
fn older_gb_readers_and_makebook_keep_to_256() {
    let mut v3 = gb::READER.to_vec();
    let at = v3.windows(15).position(|w| w == b"makebook-rs gb ").unwrap() + 15;
    v3[at] = b'3';
    let Err(e) = gb::build(&v3, &font(), &text(), &gb::Options::default()) else { panic!("built") };
    assert!(e.to_string().contains("more than 256 glyphs"), "{e}");
    // Below the limit, the old layout: 33-byte records from the glyph bank.
    let short: String = (0..200).map(han).collect::<String>() + "\n";
    let built = gb::build(&v3, &font(), &short, &gb::Options::default()).unwrap();
    assert_eq!(built.glyph_limit, 256);
    let rom = &built.rom;
    let first = u16::from_le_bytes([rom[0x155], rom[0x156]]) as usize * gb::BANK;
    let record = font().glyph(built.glyphs[0]).unwrap().record();
    assert_eq!(&rom[first + 0x60 * GLYPH_LEN..][..GLYPH_LEN], &record[..]);
}

#[test]
fn the_gba_reader_takes_4096_glyphs() {
    let font = font();
    let built = gba::build::build(gba::READER, &font, &text(), &gba::build::Options::default()).unwrap();
    assert_eq!(built.glyph_limit, 4096);
    let book = GbaBook::new(&built.rom);
    let mut seen = 0;
    for line in &built.lines {
        for item in items(line) {
            if let Item::Glyph(g) = item {
                if g < 0x60 {
                    continue;
                }
                let want = font.glyph(built.glyphs[g - 0x60]).unwrap();
                let got = book.glyph(g);
                assert_eq!(got.width, u32::from(want.width), "glyph {g:#x}");
                assert!((0..16).all(|y| got.row(y) == want.rows[y]), "glyph {g:#x}'s rows");
                seen += 1;
            }
        }
    }
    assert_eq!(seen, COUNT);
}
