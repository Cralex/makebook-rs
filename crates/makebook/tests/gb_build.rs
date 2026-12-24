//! A GB book from a synthetic template, font and picture (no reference
//! files needed: the template is a blank stand-in of the right size).

use makebook::gb::{build, Book, Options, BANK};
use makebook::Font;

/// An uncompressed 1-bit BMP, 160×24, bottom-up: the top row starts
/// `F0 0F AA 55`, the rest is blank.
fn bmp() -> Vec<u8> {
    let (w, h, row_len) = (160u32, 24u32, 20usize);
    let mut f = b"BM".to_vec();
    f.extend((62 + row_len as u32 * h).to_le_bytes());
    f.extend([0; 4]);
    f.extend(62u32.to_le_bytes());
    f.extend(40u32.to_le_bytes());
    f.extend(w.to_le_bytes());
    f.extend(h.to_le_bytes());
    f.extend(1u16.to_le_bytes()); // planes
    f.extend(1u16.to_le_bytes()); // bits per pixel
    f.extend([0; 4]); // no compression
    f.extend((row_len as u32 * h).to_le_bytes());
    f.extend([0; 8]);
    f.extend(2u32.to_le_bytes());
    f.extend([0; 4]);
    f.extend([0xFF, 0xFF, 0xFF, 0, 0, 0, 0, 0]); // white, black
    for y in (0..h).rev() {
        let mut row = [0u8; 20];
        if y == 0 {
            row[..4].copy_from_slice(&[0xF0, 0x0F, 0xAA, 0x55]);
        }
        f.extend(row);
    }
    f
}

/// A line of ten picture tiles numbered from `first`.
fn tiles(first: u8) -> Vec<u8> {
    let mut l = vec![0x01, 0x00];
    for n in first..first + 10 {
        l.extend([0x80, n]);
    }
    l
}

#[test]
fn chapters_volumes_and_a_picture() {
    let dir = std::env::temp_dir().join(format!("makebook-gb-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.bmp"), bmp()).unwrap();

    let mut font = Font::new("test", 12);
    for g in font.glyphs.iter_mut().take(0x80).skip(0x20) {
        g.width = 6;
    }
    let opts = Options {
        cart_title: "BRtest".into(),
        title1: "T".into(),
        title2: "A".into(),
        base_dir: dir.clone(),
        scroll_language: 20,
        splash_count: 5,
        ..Default::default()
    };
    let text = "~vPart\n\nFirst para.\n\n~cOne\n\nText ~b{p.bmp} after.\n\n~cTwo\n\nEnd.\n";
    let built = build(&vec![0; 0x20000], &font, text, &opts).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert!(built.warnings.is_empty(), "{:?}", built.warnings);

    let rom = &built.rom;
    let book = Book::new(rom).unwrap();
    let lines: Vec<Vec<u8>> = book.lines().unwrap().into_iter().map(|(_, l)| l).collect();
    let (row1, row2) = (tiles(0), tiles(10));
    let expected: Vec<&[u8]> = vec![
        b"T",
        b"A",
        b"Part ",
        b"\x01\x0dFirst para. ",
        b"One ",
        b"\x01\x0dText ",
        // Ten tiles across from x = 0, numbered 80 00…
        &row1,
        &row2,
        b"after. ",
        b"Two ",
        b"\x01\x0dEnd. ",
    ];
    assert_eq!(lines, expected);

    // Sectors: the volume starts sector 1 (count 1), each `~c` a new one.
    let banks = book.banks().unwrap();
    let sectors: Vec<_> = banks.iter().flat_map(|(_, s)| s.iter().map(|s| (s.lines, s.chapter, s.first_line))).collect();
    assert_eq!(sectors, [(4, 0x4001, 0), (5, 0x8002, 2), (2, 0x8003, 7)]);

    // Header.
    assert_eq!(&rom[0x134..0x143], b"BRTEST\0\0\0\0\0\0\0\0\0");
    assert_eq!(rom[0x151], 12);
    assert_eq!((rom[0x150], rom[0x152], rom[0x15B]), (20, 12, 5));
    assert_eq!(u32::from_le_bytes(rom[0x15C..0x160].try_into().unwrap()), 9);
    let header = rom[0x134..0x14D].iter().fold(0u8, |a, &b| a.wrapping_add(b));
    assert_eq!(rom[0x14D], 0u8.wrapping_sub(0x19).wrapping_sub(header));
    let sum = rom.iter().enumerate().filter(|(i, _)| !(0x14E..0x150).contains(i)).fold(0u16, |a, (_, &b)| a.wrapping_add(u16::from(b)));
    assert_eq!(u16::from_be_bytes([rom[0x14E], rom[0x14F]]), sum);

    // The tiles follow ASCII in the glyph bank: width 16, the BMP's bits.
    let glyphs = usize::from(u16::from_le_bytes([rom[0x155], rom[0x156]])) * BANK;
    let tile = |n: usize| &rom[glyphs + 33 * (0x60 + n)..][..33];
    assert_eq!(&tile(0)[..3], [16, 0xF0, 0x0F]);
    assert_eq!(&tile(1)[..3], [16, 0xAA, 0x55]);
    assert!(tile(2)[1..].iter().all(|&b| b == 0));
    assert_eq!(rom.len().count_ones(), 1);
}

#[test]
fn centered_title() {
    let mut font = Font::new("test", 12);
    for g in font.glyphs.iter_mut().take(0x80).skip(0x20) {
        g.width = 6;
    }
    // (160 − 4 × 6) / 6 / 2 = 11 spaces; text too wide gets none.
    assert_eq!(font.center("  Book ", 160), format!("{}Book", " ".repeat(11)));
    assert_eq!(font.center(&"x".repeat(30), 160), "x".repeat(30));
}

#[test]
fn unusable_picture_is_a_placeholder() {
    let dir = std::env::temp_dir().join(format!("makebook-gb-narrow-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // 160 wide but 24 high: not a multiple of a 16-pixel line.
    std::fs::write(dir.join("p.bmp"), bmp()).unwrap();
    let mut font = Font::new("test", 16);
    for g in font.glyphs.iter_mut().take(0x80).skip(0x20) {
        g.width = 6;
    }
    let opts = Options { base_dir: dir.clone(), ..Default::default() };
    let built = build(&vec![0; 0x20000], &font, "A\n\n~b{p.bmp}\n\nB\n", &opts).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(built.warnings.len(), 1, "{:?}", built.warnings);
    let lines: Vec<&[u8]> = built.lines.iter().map(|l| &l[..]).collect();
    let expected: Vec<&[u8]> = vec![b"\x01\x0dA ", b"\x01\x0d", b"\x01\x0d", b"\x01\x0d", b"\x01\x0dB "];
    assert_eq!(lines, expected);
}

#[test]
fn right_to_left_lines() {
    let mut font = Font::new("test", 12);
    for g in font.glyphs.iter_mut().take(0x80).skip(0x20) {
        g.width = 6;
    }
    for c in ['א', 'ב', 'ג', 'ד'] {
        font.glyphs[c as usize].width = 6;
    }
    // Hebrew: each line reversed, after `01 x`, x = 160 − (13 + 5 × 6 + 6).
    let opts = Options { writing: makebook::Writing::Hebrew, ..Default::default() };
    let built = build(&vec![0; 0x20000], &font, "אב גד\n", &opts).unwrap();
    assert_eq!(built.lines, [vec![0x01, 111, b' ', 0x80, 0, 0x80, 1, b' ', 0x80, 2, 0x80, 3]]);

    // Arabic: lam then alef is shaped into the lam-alef ligature (U+FEFB),
    // measured with its own width.
    for (c, w) in [('\u{0644}', 5), ('\u{0627}', 4), ('\u{FEDF}', 7), ('\u{FE8E}', 3), ('\u{FEFB}', 9)] {
        font.glyphs[c as usize].width = w;
    }
    let opts = Options { writing: makebook::Writing::Arabic, ..Default::default() };
    let built = build(&vec![0; 0x20000], &font, "\u{0644}\u{0627}\n", &opts).unwrap();
    assert_eq!(built.lines, [vec![0x01, 160 - 13 - 9 - 6, b' ', 0x80, 0]]);
}
