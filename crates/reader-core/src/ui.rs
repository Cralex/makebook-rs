//! The reader: its screens, controls and what it remembers.
//!
//! The GBA shell feeds [`Reader::tick`] the buttons each frame, calls
//! [`Reader::draw`] when it says the screen changed, and saves
//! [`Reader::state`] when that changes.

use crate::book::{field, Book};
use crate::draw::{self, Frame, LinkSpan, Scheme, SCHEMES};
use crate::lz77;
use crate::text::Text;

pub const SCREEN_W: i32 = 240;
pub const SCREEN_H: i32 = 160;

/// Buttons, as bits of the GBA's KEYINPUT register (set = pressed).
pub mod key {
    pub const A: u16 = 1 << 0;
    pub const B: u16 = 1 << 1;
    pub const SELECT: u16 = 1 << 2;
    pub const START: u16 = 1 << 3;
    pub const RIGHT: u16 = 1 << 4;
    pub const LEFT: u16 = 1 << 5;
    pub const UP: u16 = 1 << 6;
    pub const DOWN: u16 = 1 << 7;
    pub const R: u16 = 1 << 8;
    pub const L: u16 = 1 << 9;
    pub const ANY: u16 = 0x3FF;
}

/// How far Up and Down move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scroll {
    Line,
    Page,
    Chapter,
    Volume,
}

impl Scroll {
    const ALL: [Scroll; 4] = [Scroll::Line, Scroll::Page, Scroll::Chapter, Scroll::Volume];

    fn label(self) -> &'static [u8] {
        match self {
            Scroll::Line => b"Line",
            Scroll::Page => b"Page",
            Scroll::Chapter => b"Chap",
            Scroll::Volume => b"Vol",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Splash(u32),
    Cover,
    Reading,
}

/// Links visible on screen, for the cursor: (screen line, span).
const MAX_LINKS: usize = 32;
const LINKS_PER_LINE: usize = 4;
const HISTORY: usize = 16;

/// Frames a direction is held before it repeats, then between repeats.
const REPEAT_DELAY: u32 = 18;
const REPEAT_EVERY: u32 = 4;

/// Length of [`Reader::state`].
pub const STATE_LEN: usize = 16;
const STATE_MAGIC: [u8; 4] = *b"MBR1";

pub struct Reader<'a> {
    book: Book<'a>,
    text: &'a mut Text,
    screen: Screen,
    /// Frames the current splash has been shown.
    shown: u32,
    /// First line on screen.
    top: u32,
    scroll: Scroll,
    bars: bool,
    scheme: usize,
    cursor_mode: bool,
    /// Index into `links` of the link under the cursor.
    cursor: usize,
    links: [(u32, LinkSpan); MAX_LINKS],
    link_count: usize,
    history: [u32; HISTORY],
    history_len: usize,
    held_for: u32,
    dirty: bool,
}

impl<'a> Reader<'a> {
    /// A reader of `book`, keeping its text in `text` (about 25 KB).
    pub fn new(book: Book<'a>, text: &'a mut Text) -> Self {
        text.forget();
        Reader {
            book,
            text,
            screen: if book.splash_count() > 0 { Screen::Splash(0) } else { Screen::Cover },
            shown: 0,
            top: 0,
            scroll: Scroll::Page,
            bars: true,
            scheme: 0,
            cursor_mode: false,
            cursor: 0,
            links: [(0, LinkSpan { n: 0, song: false, x0: 0, x1: 0 }); MAX_LINKS],
            link_count: 0,
            history: [0; HISTORY],
            history_len: 0,
            held_for: 0,
            dirty: true,
        }
    }

    /// What to save: position and settings, tied to this book.
    pub fn state(&self) -> [u8; STATE_LEN] {
        let mut s = [0u8; STATE_LEN];
        s[..4].copy_from_slice(&STATE_MAGIC);
        s[4..8].copy_from_slice(&self.book_id().to_le_bytes());
        s[8..12].copy_from_slice(&self.top.to_le_bytes());
        s[12] = Scroll::ALL.iter().position(|&m| m == self.scroll).unwrap_or(1) as u8;
        s[13] = self.scheme as u8;
        s[14] = u8::from(self.bars);
        s
    }

    /// Take back a saved state, if it is this book's.
    pub fn restore(&mut self, s: &[u8]) {
        if s.len() < STATE_LEN || s[..4] != STATE_MAGIC || s[4..8] != self.book_id().to_le_bytes() {
            return;
        }
        self.top = u32::from_le_bytes([s[8], s[9], s[10], s[11]]).min(self.book.line_count().saturating_sub(1));
        self.scroll = Scroll::ALL.get(usize::from(s[12])).copied().unwrap_or(Scroll::Page);
        self.scheme = usize::from(s[13]) % SCHEMES.len();
        self.bars = s[14] != 0;
        self.dirty = true;
    }

    /// Tells books apart in a save: line count and title.
    fn book_id(&self) -> u32 {
        let mut h = 0x811C_9DC5u32 ^ self.book.line_count();
        for &b in self.book.title() {
            h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
        h
    }

    fn scheme(&self) -> Scheme {
        SCHEMES[self.scheme % SCHEMES.len()]
    }

    fn bar_height(&self) -> i32 {
        (self.book.line_height() as i32).min(16) + 2
    }

    /// The text area: top y and number of whole lines.
    fn text_area(&self) -> (i32, u32) {
        let lh = self.book.line_height() as i32;
        let (y0, h) = if self.bars { (self.bar_height(), SCREEN_H - 2 * self.bar_height()) } else { (0, SCREEN_H) };
        (y0, (h / lh).max(1) as u32)
    }

    fn last_top(&self) -> u32 {
        self.book.line_count().saturating_sub(self.text_area().1)
    }

    fn go(&mut self, line: u32) {
        let line = line.min(self.last_top());
        if line != self.top {
            self.top = line;
            self.cursor = 0;
            self.dirty = true;
        }
    }

    fn modes_available(&self, m: Scroll) -> bool {
        match m {
            Scroll::Chapter => self.book.line_list(field::HEADINGS).next().is_some(),
            Scroll::Volume => self.book.line_list(field::VOLUMES).next().is_some(),
            _ => true,
        }
    }

    fn step(&mut self, down: bool) {
        let page = self.text_area().1;
        let target = match self.scroll {
            Scroll::Line if down => self.top + 1,
            Scroll::Line => self.top.saturating_sub(1),
            Scroll::Page if down => self.top + page,
            Scroll::Page => self.top.saturating_sub(page),
            Scroll::Chapter | Scroll::Volume => {
                let list = self.book.line_list(if self.scroll == Scroll::Chapter { field::HEADINGS } else { field::VOLUMES });
                if down {
                    list.filter(|&l| l > self.top).min().unwrap_or(self.book.line_count())
                } else {
                    list.filter(|&l| l < self.top).max().unwrap_or(0)
                }
            }
        };
        self.go(target);
    }

    fn change_mode(&mut self, forward: bool) {
        let n = Scroll::ALL.len();
        let mut i = Scroll::ALL.iter().position(|&m| m == self.scroll).unwrap_or(0);
        for _ in 0..n {
            i = if forward { (i + 1) % n } else { (i + n - 1) % n };
            if self.modes_available(Scroll::ALL[i]) {
                break;
            }
        }
        self.scroll = Scroll::ALL[i];
        self.dirty = true;
    }

    fn follow(&mut self) {
        let Some(&(_, span)) = self.links[..self.link_count].get(self.cursor) else { return };
        if span.song {
            return; // Music isn't played yet.
        }
        if let Some(target) = self.book.link_target(span.n) {
            if self.history_len == HISTORY {
                self.history.copy_within(1.., 0);
                self.history_len -= 1;
            }
            self.history[self.history_len] = self.top;
            self.history_len += 1;
            self.go(target);
        }
    }

    fn back(&mut self) {
        if self.history_len > 0 {
            self.history_len -= 1;
            let to = self.history[self.history_len];
            self.go(to);
        }
    }

    fn move_cursor(&mut self, forward: bool) {
        if forward && self.cursor + 1 < self.link_count {
            self.cursor += 1;
        } else if !forward && self.cursor > 0 && self.link_count > 0 {
            self.cursor -= 1;
        } else {
            // No more links this way: scroll a line instead.
            let top = self.top;
            self.go(if forward { top + 1 } else { top.saturating_sub(1) });
            if !forward && self.top != top {
                self.cursor = usize::MAX; // The last link, once drawn.
            }
        }
        self.dirty = true;
    }

    /// One frame: `pressed` are buttons newly down, `held` all buttons
    /// down. Returns whether the screen needs drawing.
    pub fn tick(&mut self, pressed: u16, held: u16) -> bool {
        // Up and Down repeat while held.
        let dirs = key::UP | key::DOWN;
        let mut act = pressed;
        if held & dirs != 0 && pressed & dirs == 0 {
            self.held_for += 1;
            if self.held_for >= REPEAT_DELAY && (self.held_for - REPEAT_DELAY) % REPEAT_EVERY == 0 {
                act |= held & dirs;
            }
        } else {
            self.held_for = 0;
        }
        match self.screen {
            Screen::Splash(n) => {
                self.shown += 1;
                let frames = self.book.splash(n).map_or(0, |s| s.frames);
                if pressed & key::ANY != 0 || (frames > 0 && self.shown >= frames) {
                    self.shown = 0;
                    self.screen = if n + 1 < self.book.splash_count() { Screen::Splash(n + 1) } else { Screen::Cover };
                    self.dirty = true;
                }
            }
            Screen::Cover => {
                if pressed & key::ANY != 0 {
                    self.screen = Screen::Reading;
                    self.dirty = true;
                }
            }
            Screen::Reading => self.reading(act),
        }
        core::mem::take(&mut self.dirty)
    }

    fn reading(&mut self, act: u16) {
        if act & key::L != 0 {
            self.bars = !self.bars;
            self.go(self.top);
            self.dirty = true;
        }
        if act & key::R != 0 {
            self.cursor_mode = !self.cursor_mode;
            self.cursor = 0;
            self.dirty = true;
        }
        if act & key::SELECT != 0 {
            self.scheme = (self.scheme + 1) % SCHEMES.len();
            self.dirty = true;
        }
        if act & key::B != 0 {
            self.back();
        }
        if self.cursor_mode {
            if act & (key::DOWN | key::RIGHT) != 0 {
                self.move_cursor(true);
            }
            if act & (key::UP | key::LEFT) != 0 {
                self.move_cursor(false);
            }
            if act & key::A != 0 {
                self.follow();
            }
        } else {
            if act & key::DOWN != 0 {
                self.step(true);
            }
            if act & key::UP != 0 {
                self.step(false);
            }
            if act & key::RIGHT != 0 {
                self.change_mode(true);
            }
            if act & key::LEFT != 0 {
                self.change_mode(false);
            }
        }
    }

    pub fn draw(&mut self, f: &mut Frame) {
        match self.screen {
            Screen::Splash(n) => self.draw_splash(n, f),
            Screen::Cover => self.draw_cover(f),
            Screen::Reading => self.draw_reading(f),
        }
    }

    fn draw_splash(&self, n: u32, f: &mut Frame) {
        f.fill(0, 0, SCREEN_W, SCREEN_H, 0);
        let Some(s) = self.book.splash(n) else { return };
        let (w, h) = (s.width.min(SCREEN_W as u32) as i32, s.height.min(SCREEN_H as u32) as i32);
        let (x0, y0) = ((SCREEN_W - w) / 2, (SCREEN_H - h) / 2);
        let place = Place { w, h, x0, y0, width: s.width as usize, stride: f.stride };
        if s.lz77 {
            // Matches read the output back, so pixels cut off by the screen
            // would be lost: splash screens are at most the screen's size.
            lz77::decode(s.data, &mut OnScreen { place, px: &mut *f.px });
        } else {
            for i in 0..(s.width * s.height) as usize {
                if let (Some(o), Some(b)) = (place.at(2 * i), s.data.get(2 * i..2 * i + 2)) {
                    f.px[o] = u16::from_le_bytes([b[0], b[1]]);
                }
            }
        }
    }

    fn draw_cover(&self, f: &mut Frame) {
        let s = self.scheme();
        f.fill(0, 0, SCREEN_W, SCREEN_H, s.paper);
        let lh = self.book.line_height() as i32;
        let (title, author) = (self.book.title(), self.book.author());
        let tw = draw::width(&self.book, title);
        let aw = draw::width(&self.book, author);
        let y = SCREEN_H / 2 - lh - 4;
        draw::draw_text(&self.book, title, f, (SCREEN_W - tw).max(0) / 2, y, s.text);
        f.fill(SCREEN_W / 2 - 30, y + lh + 3, 60, 1, s.text);
        draw::draw_text(&self.book, author, f, (SCREEN_W - aw).max(0) / 2, y + lh + 8, s.text);
    }

    fn draw_reading(&mut self, f: &mut Frame) {
        let s = self.scheme();
        let lh = self.book.line_height() as i32;
        let (y0, rows) = self.text_area();
        let book = self.book;
        self.link_count = 0;
        let mut spans = [None; LINKS_PER_LINE];
        for i in 0..rows {
            let n = self.top + i;
            let y = y0 + i as i32 * lh;
            let line = self.text.line(&book, n);
            draw::draw_line(&book, line, f, 0, y, 0, lh, &s, &mut spans);
            for span in spans.iter().flatten() {
                if self.link_count < MAX_LINKS {
                    self.links[self.link_count] = (i, *span);
                    self.link_count += 1;
                }
            }
        }
        let used = y0 + rows as i32 * lh;
        let bottom = if self.bars { SCREEN_H - self.bar_height() } else { SCREEN_H };
        f.fill(0, used, SCREEN_W, bottom - used, s.paper);
        if self.cursor_mode && self.link_count > 0 {
            self.cursor = self.cursor.min(self.link_count - 1);
            let (i, span) = self.links[self.cursor];
            let y = y0 + i as i32 * lh + lh.min(16) - 1;
            f.fill(span.x0, y, (span.x1 - span.x0).max(2), 1, s.link);
        }
        if self.bars {
            self.draw_bars(f, &s);
        }
    }

    fn draw_bars(&self, f: &mut Frame, s: &Scheme) {
        let bh = self.bar_height();
        let book = &self.book;
        // Top: title, and how far through the book.
        f.fill(0, 0, SCREEN_W, bh, s.bar);
        let mut buf = [0u8; 12];
        let count = book.line_count().max(1);
        let percent = number(&mut buf, (u64::from(self.top) * 100 / u64::from(count)) as u32, b"%");
        let pw = draw::width(book, percent);
        draw::draw_text(book, percent, f, SCREEN_W - pw - 3, 1, s.bar_text);
        let mut title = Frame { px: &mut *f.px, stride: f.stride, width: SCREEN_W - pw - 8, height: bh };
        draw::draw_text(book, book.title(), &mut title, 3, 1, s.bar_text);
        // Bottom: scroll modes (or the cursor), and the line number.
        let y = SCREEN_H - bh;
        f.fill(0, y, SCREEN_W, bh, s.bar);
        let mut x = 3;
        if self.cursor_mode {
            draw::draw_text(book, b"Links: A follow, B back", f, x, y + 1, s.bar_text);
        } else {
            for m in Scroll::ALL {
                if !self.modes_available(m) {
                    continue;
                }
                let w = draw::width(book, m.label());
                if m == self.scroll {
                    f.fill(x - 2, y + 1, w + 4, bh - 2, s.bar_text);
                    draw::draw_text(book, m.label(), f, x, y + 1, s.bar);
                } else {
                    draw::draw_text(book, m.label(), f, x, y + 1, s.bar_text);
                }
                x += w + 10;
            }
        }
        let line = number(&mut buf, self.top + 1, b"");
        let lw = draw::width(book, line);
        draw::draw_text(book, line, f, SCREEN_W - lw - 3, y + 1, s.bar_text);
    }
}

/// Where a picture's bytes go on screen.
#[derive(Clone, Copy)]
struct Place {
    w: i32,
    h: i32,
    x0: i32,
    y0: i32,
    width: usize,
    stride: usize,
}

impl Place {
    /// The screen pixel holding byte `i` of the picture.
    fn at(&self, i: usize) -> Option<usize> {
        let p = i / 2;
        let (x, y) = ((p % self.width) as i32, (p / self.width) as i32);
        (x < self.w && y < self.h).then(|| (self.y0 + y) as usize * self.stride + (self.x0 + x) as usize)
    }
}

struct OnScreen<'f> {
    place: Place,
    px: &'f mut [u16],
}

impl lz77::Output for OnScreen<'_> {
    fn put(&mut self, i: usize, b: u8) {
        if let Some(o) = self.place.at(i) {
            let v = self.px[o];
            self.px[o] = if i % 2 == 0 { (v & 0xFF00) | u16::from(b) } else { (v & 0x00FF) | (u16::from(b) << 8) };
        }
    }

    fn get(&self, i: usize) -> u8 {
        self.place.at(i).map_or(0, |o| if i % 2 == 0 { self.px[o] as u8 } else { (self.px[o] >> 8) as u8 })
    }
}

/// `n` in decimal followed by `suffix`, in `buf`.
fn number<'b>(buf: &'b mut [u8; 12], mut n: u32, suffix: &[u8]) -> &'b [u8] {
    let mut digits = [0u8; 10];
    let mut k = 0;
    loop {
        digits[k] = b'0' + (n % 10) as u8;
        k += 1;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    for i in 0..k {
        buf[i] = digits[k - 1 - i];
    }
    buf[k..k + suffix.len()].copy_from_slice(suffix);
    &buf[..k + suffix.len()]
}
