//! The music player, and which songs the reader cues as it is read.

use makebook::font::Font;
use makebook::gba::build::{build, Options};
use makebook::midi;
use makebook_reader_core::music::{Player, SAMPLES};
use makebook_reader_core::text::Text;
use makebook_reader_core::draw::Frame;
use makebook_reader_core::ui::{key, Reader, SCREEN_H, SCREEN_W, STATE_LEN};
use makebook_reader_core::Book;

/// A MIDI file of one track at 96 ticks a beat (120 bpm, so a beat is 30
/// frames once converted), from (delta ticks, event bytes).
fn smf(events: &[(u32, &[u8])]) -> Vec<u8> {
    let mut track = Vec::new();
    for &(delta, ev) in events {
        assert!(delta < 128);
        track.push(delta as u8);
        track.extend(ev);
    }
    track.extend([0x00, 0xFF, 0x2F, 0x00]);
    let mut f = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk".to_vec();
    f.extend((track.len() as u32).to_be_bytes());
    f.extend(track);
    f
}

/// One note for a beat, then a beat of silence.
fn one_note() -> Vec<u8> {
    smf(&[(0, &[0x90, 60, 100]), (96, &[0x80, 60, 0]), (96, &[0xB0, 7, 100])])
}

fn rms(s: &[i8]) -> f64 {
    (s.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>() / s.len() as f64).sqrt()
}

/// Play `frames` frames; the loudness of each.
fn run(player: &mut Player, frames: usize) -> Vec<f64> {
    let mut out = [0i8; SAMPLES];
    (0..frames)
        .map(|_| {
            player.frame();
            player.mix(&mut out);
            rms(&out)
        })
        .collect()
}

#[test]
fn a_note_sounds_and_the_song_ends() {
    let song = midi::convert(&one_note()).unwrap();
    let mut p = Player::new();
    p.play(&song.midi, song.percussion, false);
    let levels = run(&mut p, 200);
    assert!(levels[1] > 10.0, "the note sounds: {}", levels[1]);
    assert!(levels[80] < 1.0, "and has faded a beat after it ends: {}", levels[80]);
    assert!(!p.playing());
    assert!(p.take_ended());
    assert!(!p.take_ended(), "asked once");
}

#[test]
fn a_looping_song_starts_again() {
    let song = midi::convert(&one_note()).unwrap();
    let mut p = Player::new();
    p.play(&song.midi, song.percussion, true);
    let levels = run(&mut p, 200);
    assert!(p.playing());
    assert!(!p.take_ended());
    // Two beats a time round: the note sounds again at about frame 61.
    assert!(levels[75] > 10.0, "{:?}", &levels[55..80]);
}

#[test]
fn more_notes_than_voices_take_the_oldest() {
    let on: Vec<[u8; 3]> = (0..12).map(|i| [0x90, 48 + i * 2, 100]).collect();
    let mut events: Vec<(u32, &[u8])> = on.iter().map(|e| (1, &e[..])).collect();
    events.push((96, &[0xB0, 7, 100])); // a beat more before the end
    let song = midi::convert(&smf(&events)).unwrap();
    let mut p = Player::new();
    p.play(&song.midi, song.percussion, false);
    let levels = run(&mut p, 30);
    // The first event comes a tick late (as in Makebook's conversion).
    assert!(levels[2..].iter().all(|&l| l > 5.0), "{levels:?}");
}

#[test]
fn drums_and_bends_play() {
    let events: &[(u32, &[u8])] = &[
        (0, &[0x99, 36, 120]),
        (0, &[0x99, 42, 100]),
        (0, &[0x90, 60, 100]),
        (10, &[0xE0, 0x00, 0x60]),
        (10, &[0x99, 38, 120]),
        (10, &[0x99, 49, 120]),
    ];
    let song = midi::convert(&smf(events)).unwrap();
    assert_eq!(song.percussion, 9);
    let mut p = Player::new();
    p.play(&song.midi, song.percussion, false);
    let levels = run(&mut p, 120);
    assert!(levels[5] > 10.0 && levels[40] > 1.0);
}

#[test]
fn stop_fades_out() {
    let song = midi::convert(&smf(&[(0, &[0xC0, 16]), (0, &[0x90, 60, 100]), (90, &[0x80, 60, 0])])).unwrap();
    let mut p = Player::new();
    p.play(&song.midi, song.percussion, true);
    run(&mut p, 10);
    p.stop();
    let levels = run(&mut p, 30);
    assert!(levels[0] > 1.0 && levels[29] == 0.0);
    assert!(!p.playing() && !p.take_ended());
}

/// A book with two songs: the cover plays `a`, the text has links to `b`,
/// background music `a` from line 100 and none from line 200.
fn book() -> Vec<u8> {
    // A folder of its own for each call: tests run at the same time.
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("makebook-reader-music-{}-{call}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.mid"), one_note()).unwrap();
    std::fs::write(dir.join("b.mid"), one_note()).unwrap();
    let mut font = Font::new("test", 12);
    for g in font.glyphs.iter_mut().skip(0x20).take(0x60) {
        g.width = 5;
        g.rows[4] = 0xF000;
    }
    let mut source = String::from("~mc{a.mid}~p{b.mid}Play b~/p\n\n");
    for n in 1..300 {
        let mark = match n {
            100 => "~mt{a.mid}",
            200 => "~mt{}",
            _ => "",
        };
        source += &format!("{mark}Line {n}\n\n");
    }
    let opts = Options { title: "Music".into(), base_dir: dir.clone(), ..Options::default() };
    let built = build(makebook::gba::READER, &font, &source, &opts).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert!(built.warnings.is_empty(), "{:?}", built.warnings);
    built.rom
}

/// Press and release a key, drawing as the shell does (which finds the
/// links on screen for the cursor).
fn press(r: &mut Reader, k: u16) {
    let mut px = vec![0u16; (SCREEN_W * SCREEN_H) as usize];
    for bits in [k, 0] {
        if r.tick(bits, bits) {
            r.draw(&mut Frame { px: &mut px, stride: SCREEN_W as usize, width: SCREEN_W, height: SCREEN_H });
        }
    }
}

#[test]
fn the_reader_cues_the_books_songs() {
    let rom = book();
    let b = Book::new(&rom);
    assert_eq!(b.song_count(), 2);
    assert_eq!((b.splash_song(), b.cover_song()), (None, Some(0)));
    assert_eq!((b.text_song(0), b.text_song(100), b.text_song(250)), (None, Some(Some(0)), Some(None)));

    let mut text = Box::new(Text::default());
    let mut r = Reader::new(b, &mut text);
    assert_eq!(r.cue().song, None);
    r.tick(0, 0);
    let cover = r.cue();
    assert_eq!((cover.song, cover.looping), (Some(0), false), "the cover's song");

    press(&mut r, key::A);
    assert_eq!(r.cue(), cover, "plays on into the text, which has no music yet");

    // The link plays b once; A again stops it.
    press(&mut r, key::R);
    press(&mut r, key::A);
    let link = r.cue();
    assert_eq!((link.song, link.looping), (Some(1), false));
    press(&mut r, key::A);
    assert_eq!(r.cue().song, None);
    // B leaves cursor mode, as there is nothing to go back to: Down then
    // turns the page.
    press(&mut r, key::B);
    let state = r.state();
    press(&mut r, key::DOWN);
    assert_ne!(r.state()[8..12], state[8..12]);
    press(&mut r, key::UP);

    // Background music from line 100, looping.
    for _ in 0..12 {
        press(&mut r, key::DOWN);
    }
    let bg = r.cue();
    assert_eq!((bg.song, bg.looping), (Some(0), true), "{bg:?}");
    press(&mut r, key::DOWN);
    assert_eq!(r.cue(), bg, "turning pages in it doesn't start it again");

    // Silence from line 200.
    for _ in 0..10 {
        press(&mut r, key::DOWN);
    }
    assert_eq!(r.cue().song, None);
    // Back to the background.
    for _ in 0..6 {
        press(&mut r, key::UP);
    }
    assert_eq!(r.cue().song, Some(0));
}

#[test]
fn a_link_song_gives_way_to_the_background_when_it_ends() {
    let rom = book();
    let mut text = Box::new(Text::default());
    let mut r = Reader::new(Book::new(&rom), &mut text);
    press(&mut r, key::A); // past the cover
    press(&mut r, key::R);
    press(&mut r, key::A);
    assert_eq!(r.cue().song, Some(1));
    r.song_ended();
    assert_eq!(r.cue().song, None, "no background on line 0");
}

#[test]
fn the_music_setting_turns_it_off_and_is_saved() {
    let rom = book();
    let mut text = Box::new(Text::default());
    let mut r = Reader::new(Book::new(&rom), &mut text);
    r.tick(0, 0);
    assert_eq!(r.cue().song, Some(0));
    press(&mut r, key::A);
    press(&mut r, key::SELECT);
    for _ in 0..4 {
        press(&mut r, key::DOWN);
    }
    assert_eq!(r.volume(), 1);
    press(&mut r, key::LEFT);
    assert_eq!(r.volume(), 0, "loud");
    let serial = r.cue().serial;
    press(&mut r, key::LEFT);
    assert_eq!(r.cue().song, None, "off");
    assert_ne!(r.cue().serial, serial);
    let state: [u8; STATE_LEN] = r.state();

    let mut text2 = Box::new(Text::default());
    let mut r2 = Reader::new(Book::new(&rom), &mut text2);
    r2.restore(&state);
    r2.tick(0, 0);
    assert_eq!(r2.cue().song, None, "still off after a restart");
    press(&mut r2, key::A);
    press(&mut r2, key::SELECT);
    for _ in 0..4 {
        press(&mut r2, key::DOWN);
    }
    press(&mut r2, key::RIGHT);
    assert_eq!(r2.volume(), 0);
}
