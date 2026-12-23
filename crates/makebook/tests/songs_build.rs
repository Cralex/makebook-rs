//! Books with songs, built from a synthetic MIDI file (no reference files
//! needed: the template is a blank stand-in of the right size).

use makebook::gba::build::{build, Options};
use makebook::gba::Book;
use makebook::{midi, Font};

const TEMPLATE_LEN: usize = 0x1FC0E;

fn smf() -> Vec<u8> {
    let track: &[u8] = &[0x00, 0x90, 60, 100, 0x60, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00];
    let mut f = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk".to_vec();
    f.extend((track.len() as u32).to_be_bytes());
    f.extend(track);
    f
}

fn u32_at(rom: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(rom[at..at + 4].try_into().unwrap())
}

#[test]
fn songs_links_and_music_records() {
    let dir = std::env::temp_dir().join(format!("makebook-songs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.mid"), smf()).unwrap();
    std::fs::write(dir.join("b.mid"), smf()).unwrap();

    let mut font = Font::new("test", 12);
    for g in font.glyphs.iter_mut().take(0x80).skip(0x20) {
        g.width = 6;
    }
    let mut instruments = vec![0xAB; 0x2B8];
    instruments.extend([0xCD; 5]);
    let opts = Options { base_dir: dir.clone(), instruments: Some(instruments.clone()), ..Default::default() };
    // 40 characters of 6 px wrap; the play link spans the wrap.
    let text = "~ms{b.mid}~mc{a.mid}~mt{a.mid}Start\n\n\
                Some words before ~p{b.mid}a link that wraps onto the next line~/p done.\n\n\
                ~mt{}~p{missing.mid}Not a song~/p\n";
    let built = build(&vec![0; TEMPLATE_LEN], &font, text, &opts).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(built.warnings.len(), 1, "{:?}", built.warnings);
    assert!(built.warnings[0].contains("missing.mid"));

    // Songs are numbered in order of first use: b (splash) is 0, a is 1.
    let rom = &built.rom;
    let book = Book::new(rom).unwrap();
    assert_eq!(book.field(0x84).unwrap(), 2);
    let song = midi::convert(&smf()).unwrap().record();
    let (table, data) = (book.pointer(0x7C).unwrap(), book.pointer(0x80).unwrap());
    assert_eq!(u32_at(rom, table), 0);
    assert_eq!(u32_at(rom, table + 4) as usize, song.len());
    assert_eq!(&rom[data..data + song.len()], &song[..]);
    let inst = book.pointer(0x88).unwrap();
    assert_eq!(&rom[inst..inst + instruments.len()], &instruments[..]);
    assert_eq!(book.pointer(0x8C).unwrap(), inst + 0x2B8);

    // Music records: splash = song 0, cover = song 1, song 1 from line 0,
    // stop at the third paragraph's line, end.
    let rec = book.pointer(0x90).unwrap();
    let r = |i: usize| [0, 4, 8].map(|k| u32_at(rom, rec + 12 * i + k) as i32);
    let stop_line = built.lines.iter().position(|l| l.windows(3).any(|w| w == b"Not")).unwrap() as i32;
    assert_eq!([r(0), r(1), r(2), r(3), r(4)], [[0, 0, 0], [0, 0, 1], [0, 0, 1], [stop_line, 0, -1], [-1; 3]]);

    // The play link: `04 02` and the song number, repeated after the wrap,
    // ended by `04 00`. The missing song's link has only its end.
    let start = [0x04, 0x02, 0, 0, 0, 0];
    let with_start: Vec<usize> = (0..built.lines.len())
        .filter(|&i| built.lines[i].windows(6).any(|w| w == start))
        .collect();
    assert_eq!(with_start.len(), 2, "{:?}", built.lines);
    assert!(built.lines[with_start[1]].starts_with(&start));
    assert!(built.lines[with_start[1]].windows(2).any(|w| w == [0x04, 0x00]));
    let last = &built.lines[stop_line as usize];
    assert!(!last.windows(2).any(|w| w == [0x04, 0x02]));
    assert!(last.windows(2).any(|w| w == [0x04, 0x00]));
}

#[test]
fn songs_need_the_instrument_file() {
    let dir = std::env::temp_dir().join(format!("makebook-noinst-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.mid"), smf()).unwrap();
    let opts = Options { base_dir: dir.clone(), ..Default::default() };
    let r = build(&vec![0; TEMPLATE_LEN], &Font::new("t", 12), "~p{a.mid}x~/p\n", &opts);
    std::fs::remove_dir_all(&dir).ok();
    assert!(r.is_err());
}
