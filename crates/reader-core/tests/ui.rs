//! The reader's screens, driven by keys as the GBA shell drives them.

use makebook::font::Font;
use makebook::gba::build::{build, Options};
use makebook_reader_core::draw::Frame;
use makebook_reader_core::text::Text;
use makebook_reader_core::ui::{key, Reader, SCREEN_H, SCREEN_W, STATE_LEN};
use makebook_reader_core::Book;

/// A book of 300 numbered lines, in a font where every character is 5
/// pixels wide.
fn book() -> Vec<u8> {
    book_with(|n| format!("Line {n}\n\n"))
}

fn book_with(line: impl Fn(u32) -> String) -> Vec<u8> {
    let mut font = Font::new("test", 12);
    for g in font.glyphs.iter_mut().skip(0x20).take(0x60) {
        g.width = 5;
        g.rows[4] = 0xF000;
    }
    let source: String = (1..=300).map(line).collect();
    let opts = Options { title: "Test".into(), ..Options::default() };
    build(makebook::gba::READER, &font, &source, &opts).unwrap().rom
}

struct Run<'a> {
    reader: Reader<'a>,
    px: Vec<u16>,
}

impl<'a> Run<'a> {
    fn new(rom: &'a [u8], text: &'a mut Text, state: Option<&[u8]>) -> Self {
        let mut reader = Reader::new(Book::new(rom), text);
        if let Some(s) = state {
            reader.restore(s);
        }
        let mut run = Run { reader, px: vec![0; (SCREEN_W * SCREEN_H) as usize] };
        run.draw();
        run
    }

    fn draw(&mut self) {
        let mut f = Frame { px: &mut self.px, stride: SCREEN_W as usize, width: SCREEN_W, height: SCREEN_H };
        self.reader.draw(&mut f);
    }

    /// Press and release each key in turn.
    fn keys(&mut self, keys: &[u16]) {
        for &k in keys {
            for bits in [k, 0] {
                if self.reader.tick(bits, bits) {
                    self.draw();
                }
            }
        }
    }

    fn state(&self) -> [u8; STATE_LEN] {
        self.reader.state()
    }
}

fn top(s: &[u8]) -> u32 {
    u32::from_le_bytes(s[8..12].try_into().unwrap())
}

fn bookmarks(s: &[u8]) -> Vec<u32> {
    (0..usize::from(s[16])).map(|i| u32::from_le_bytes(s[32 + 48 * i..36 + 48 * i].try_into().unwrap())).collect()
}

#[test]
fn bookmarks_are_kept_in_order_and_followed() {
    let rom = book();
    let mut text = Box::new(Text::new());
    let mut run = Run::new(&rom, &mut text, None);
    run.keys(&[key::A]); // past the cover
    // Mark three places, the last one first.
    run.keys(&[key::DOWN, key::DOWN, key::DOWN, key::START, key::A, key::B]);
    let third = top(&run.state());
    run.keys(&[key::UP, key::UP, key::START, key::A, key::B]);
    let second = top(&run.state());
    run.keys(&[key::UP, key::START, key::A, key::B]);
    let first = top(&run.state());
    assert!(first < second && second < third, "{first} {second} {third}");
    assert_eq!(bookmarks(&run.state()), [first, second, third]);
    // Marking the same place again adds nothing.
    run.keys(&[key::START, key::A, key::B]);
    assert_eq!(bookmarks(&run.state()).len(), 3);
    // Go to the third, then B comes back.
    run.keys(&[key::START, key::DOWN, key::DOWN, key::DOWN, key::A]);
    assert_eq!(top(&run.state()), third);
    run.keys(&[key::B]);
    assert_eq!(top(&run.state()), first);
    // Delete the second.
    run.keys(&[key::START, key::DOWN, key::DOWN, key::SELECT, key::B]);
    assert_eq!(bookmarks(&run.state()), [first, third]);
    // The snippet is the line's text.
    let s = run.state();
    assert_eq!(&s[37..37 + usize::from(s[36])], format!("Line {}", first + 1).as_bytes());
}

#[test]
fn settings_change_and_survive_a_restart() {
    let rom = book();
    let mut text = Box::new(Text::new());
    let mut run = Run::new(&rom, &mut text, None);
    run.keys(&[key::A, key::DOWN]);
    // Colours forward, info bars off, opening screens skipped.
    run.keys(&[key::SELECT, key::RIGHT, key::DOWN, key::RIGHT, key::DOWN, key::DOWN, key::RIGHT, key::B]);
    run.keys(&[key::START, key::A, key::B]);
    let s = run.state();
    assert_eq!((s[13], s[14], s[15]), (1, 0, 1));
    drop(run);
    text.forget();
    // Restarted, it opens on the text where it was.
    let mut again = Run::new(&rom, &mut text, Some(&s));
    assert_eq!(again.state(), s);
    again.keys(&[key::DOWN]);
    assert!(top(&again.state()) > top(&s), "Down scrolls: the text is showing, not the cover");
}

#[test]
fn first_version_saves_still_restore() {
    let rom = book();
    let mut text = Box::new(Text::new());
    let mut run = Run::new(&rom, &mut text, None);
    run.keys(&[key::A, key::DOWN, key::DOWN]);
    let s = run.state();
    drop(run);
    let mut old = [0u8; 16];
    old[..4].copy_from_slice(b"MBR1");
    old[4..15].copy_from_slice(&s[4..15]);
    text.forget();
    let again = Run::new(&rom, &mut text, Some(&old));
    assert_eq!(top(&again.state()), top(&s));
    assert_eq!(bookmarks(&again.state()).len(), 0);
}

#[test]
fn the_index_is_first_in_the_bookmarks() {
    let rom = book_with(|n| if n == 100 { "~iContents\n\n".into() } else { format!("Line {n}\n\n") });
    assert_eq!(Book::new(&rom).index_line(), Some(99));
    let mut text = Box::new(Text::new());
    let mut run = Run::new(&rom, &mut text, None);
    run.keys(&[key::A, key::DOWN]);
    let was = top(&run.state());
    run.keys(&[key::START, key::A]);
    assert_eq!(top(&run.state()), 99);
    run.keys(&[key::B]);
    assert_eq!(top(&run.state()), was);
    // The second row adds a bookmark, which Select then deletes; Select on
    // the rows above deletes nothing.
    run.keys(&[key::START, key::DOWN, key::A, key::SELECT, key::SELECT, key::UP, key::SELECT, key::B]);
    assert_eq!(bookmarks(&run.state()).len(), 0);
    run.keys(&[key::START, key::DOWN, key::A, key::B]);
    assert_eq!(bookmarks(&run.state()), [was]);
    // Books without `~i` have no index row.
    assert_eq!(Book::new(&book()).index_line(), None);
}

#[test]
fn text_starts_a_pixel_from_the_left_edge() {
    let mut font = Font::new("test", 12);
    for g in font.glyphs.iter_mut().skip(0x20).take(0x60) {
        g.width = 5;
        g.rows[4] = 0xF000;
    }
    let source: String = (1..=300).map(|n| format!("Line {n}\n\n")).collect();
    let opts = Options { title: "Test".into(), indent: 0, ..Options::default() };
    let rom = build(makebook::gba::READER, &font, &source, &opts).unwrap().rom;
    let mut text = Box::new(Text::new());
    let mut run = Run::new(&rom, &mut text, None);
    run.keys(&[key::A]); // past the cover
    // Every glyph has a 4-pixel bar on its row 4, so each line has ink at
    // x = 1 and none at x = 0.
    let column = |x: usize| (0..SCREEN_H as usize).map(|y| run.px[y * SCREEN_W as usize + x]).collect::<Vec<_>>();
    let (edge, first) = (column(0), column(1));
    let paper = run.px[SCREEN_W as usize * 30 + SCREEN_W as usize - 1];
    let text_rows = (20..120).filter(|&y| first[y] != paper).count();
    assert!(text_rows > 0, "no ink at x = 1");
    assert!((20..120).all(|y| edge[y] == paper), "ink at x = 0");
}
