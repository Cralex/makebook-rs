//! Songs in the reference books (not in the repository; see
//! `reference_fonts.rs`). Their original MIDI files aren't available, so this
//! converts Makebook's converted songs again: the events must come out the
//! same, with times that differ only by rounding (a converted song plays at
//! 30 ticks a beat at 500,000 µs a beat, which is 1/60 s a tick give or take
//! 0.06%).

use std::path::PathBuf;

use makebook::gba::Book;
use makebook::midi;

fn reference(rel: &str) -> Option<Vec<u8>> {
    let root = std::env::var_os("MAKEBOOK_REFERENCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../reference"));
    std::fs::read(root.join(rel)).map_err(|_| eprintln!("skipping: {rel} not found")).ok()
}

/// (delta, event bytes) of a converted song's track, with running status
/// expanded.
fn events(midi: &[u8]) -> Vec<(u32, Vec<u8>)> {
    let mut out = Vec::new();
    let mut i = 22;
    let mut status = 0;
    while i < midi.len() {
        let mut d = 0u32;
        loop {
            let b = midi[i];
            i += 1;
            d = d << 7 | u32::from(b & 0x7F);
            if b < 0x80 {
                break;
            }
        }
        if midi[i] & 0x80 != 0 {
            status = midi[i];
            i += 1;
        }
        let n = match status & 0xF0 {
            0xC0 => 1,
            0xF0 => {
                out.push((d, midi[i - 1..].to_vec()));
                break;
            }
            _ => 2,
        };
        let mut e = vec![status];
        e.extend(&midi[i..i + n]);
        i += n;
        out.push((d, e));
    }
    out
}

fn check(rel: &str, songs_expected: usize) {
    let Some(rom) = reference(rel) else { return };
    let book = Book::new(&rom).unwrap();
    let count = book.field(0x84).unwrap() as usize;
    assert_eq!(count, songs_expected);
    let table = book.pointer(0x7C).unwrap();
    let data = book.pointer(0x80).unwrap();
    let end = book.pointer(0x88).unwrap();
    for s in 0..count {
        let off = |k: usize| u32::from_le_bytes(rom[table + 4 * k..table + 4 * k + 4].try_into().unwrap()) as usize;
        let start = data + off(s);
        let stop = if s + 1 < count { data + off(s + 1) } else { end };
        let rec = &rom[start..stop];
        let theirs = &rec[1..];
        let len = u32::from_be_bytes(theirs[18..22].try_into().unwrap()) as usize;
        let theirs = &theirs[..22 + len];
        let ours = midi::convert(theirs).unwrap_or_else(|e| panic!("{rel} song {s}: {e}"));
        assert_eq!(ours.percussion, rec[0], "{rel} song {s}: percussion channel");
        let (a, b) = (events(theirs), events(&ours.midi));
        assert_eq!(a.len(), b.len(), "{rel} song {s}: event count");
        let (mut ta, mut tb) = (0i64, 0i64);
        for (k, ((da, ea), (db, eb))) in a.iter().zip(&b).enumerate() {
            assert_eq!(ea, eb, "{rel} song {s}: event {k}");
            if k + 1 < a.len() {
                ta += i64::from(*da);
                tb += i64::from(*db);
                // Their time t frames is t ticks here, which come out as
                // t·1.00057 frames, plus 1 for the first event.
                let drift = tb - ta;
                assert!((0..=2 + ta / 1700).contains(&drift), "{rel} song {s}: event {k} at {ta} vs {tb}");
            }
        }
    }
}

#[test]
fn harry_potter_song() {
    check("Complete/Harry_Potter_-_The_Complete_Collection.gba", 1);
}

#[test]
fn sherlock_holmes_songs() {
    check("Complete/The Complete Sherlock Holmes.gba", 27);
}
