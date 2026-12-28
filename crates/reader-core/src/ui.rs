//! The reader: its screens, controls and what it remembers.
//!
//! The GBA shell feeds [`Reader::tick`] the buttons each frame, calls
//! [`Reader::draw`] when it says the screen changed, and saves
//! [`Reader::state`] when that changes.

use crate::book::{field, Book};
use crate::draw::{self, Frame, Item, LinkSpan, Scheme, SCHEMES, SCHEME_NAMES};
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

    fn name(self) -> &'static [u8] {
        match self {
            Scroll::Line => b"Line",
            Scroll::Page => b"Page",
            Scroll::Chapter => b"Chapter",
            Scroll::Volume => b"Volume",
        }
    }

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
    Bookmarks,
    Settings,
}

/// Bookmarks kept for each book.
const MAX_BOOKMARKS: usize = 20;
/// Bytes of its line a bookmark keeps, to show in the list.
const SNIPPET: usize = 43;
/// Bytes of a bookmark in the saved state.
const BOOKMARK_LEN: usize = 5 + SNIPPET;

#[derive(Clone, Copy)]
struct Bookmark {
    line: u32,
    len: u8,
    /// The start of the line's text, in the line's encoding, without
    /// links or pictures.
    snippet: [u8; SNIPPET],
}

impl Bookmark {
    const NONE: Bookmark = Bookmark { line: 0, len: 0, snippet: [0; SNIPPET] };

    fn new(line: u32, stored: &[u8]) -> Self {
        let mut b = Bookmark { line, ..Bookmark::NONE };
        let push = |bytes: &[u8], b: &mut Bookmark| {
            let n = usize::from(b.len);
            if n + bytes.len() > SNIPPET {
                return false;
            }
            b.snippet[n..n + bytes.len()].copy_from_slice(bytes);
            b.len += bytes.len() as u8;
            true
        };
        // A gap between glyphs becomes a space (an indent, nothing).
        let mut gap = false;
        // The length without trailing spaces.
        let mut keep = 0;
        for item in draw::items(stored) {
            let fits = match item {
                Item::Glyph(g) => {
                    let space = gap && b.len > 0 && push(b" ", &mut b);
                    gap = false;
                    let fits = if g < 0x60 { push(&[g as u8 + 0x20], &mut b) } else { push(&[0x80 | ((g - 0x60) >> 8) as u8, (g - 0x60) as u8], &mut b) };
                    if !fits && space {
                        b.len -= 1;
                    }
                    if fits && g != 0 {
                        keep = b.len;
                    }
                    fits
                }
                Item::Pen(_) => {
                    gap = true;
                    true
                }
                _ => true,
            };
            if !fits {
                break;
            }
        }
        b.len = keep;
        b
    }

    fn snippet(&self) -> &[u8] {
        &self.snippet[..usize::from(self.len)]
    }
}

/// A row of the bookmarks list.
#[derive(Clone, Copy)]
enum MarkRow {
    Index(u32),
    Add,
    Mark(usize),
}

/// The settings screen's rows.
/// The last, music, is only in books with songs.
const SETTINGS: [&[u8]; 5] = [b"Colours", b"Info bars", b"Scroll by", b"Opening screens", b"Music"];
/// Music volume settings; the player's loudness is the index.
const VOLUMES: [&[u8]; 4] = [b"Loud", b"Normal", b"Quiet", b"Off"];
const VOLUME_OFF: u8 = 3;

/// What the music should be doing: the GBA shell starts `song` (or stops
/// the music) whenever `serial` changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cue {
    pub song: Option<u32>,
    pub looping: bool,
    pub serial: u32,
}

/// How far the music has followed the book's opening.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum MusicPart {
    Start,
    Splash,
    Cover,
    Text,
}

/// Links visible on screen, for the cursor: (screen line, span).
const MAX_LINKS: usize = 32;
const LINKS_PER_LINE: usize = 4;
const HISTORY: usize = 16;

/// Frames a direction is held before it repeats, then between repeats.
const REPEAT_DELAY: u32 = 18;
const REPEAT_EVERY: u32 = 4;

/// Length of [`Reader::state`]: 32 bytes of position and settings, then
/// the bookmarks.
pub const STATE_LEN: usize = 32 + BOOKMARK_LEN * MAX_BOOKMARKS;
const STATE_MAGIC: [u8; 4] = *b"MBR2";
/// The first version's 16 bytes: the same position and settings.
const STATE_MAGIC_1: [u8; 4] = *b"MBR1";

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
    bookmarks: [Bookmark; MAX_BOOKMARKS],
    bookmark_count: usize,
    /// Go straight to the text, past splash screens and the cover.
    skip_opening: bool,
    /// The chosen row of a list, and the first row shown.
    sel: usize,
    sel_top: usize,
    /// A message for the bottom bar of a list, until the next key.
    note: Option<&'static [u8]>,
    dirty: bool,
    cue: Cue,
    /// Index into [`VOLUMES`].
    volume: u8,
    music_part: MusicPart,
    /// The `~mt` music in force (see [`Book::text_song`]), and the top
    /// line it was found for.
    background: Option<Option<u32>>,
    music_top: u32,
    /// The song a link is playing.
    link_song: Option<u32>,
}

impl<'a> Reader<'a> {
    /// A reader of `book`, keeping its text in `text` (about 100 KB).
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
            bookmarks: [Bookmark::NONE; MAX_BOOKMARKS],
            bookmark_count: 0,
            skip_opening: false,
            sel: 0,
            sel_top: 0,
            note: None,
            dirty: true,
            cue: Cue { song: None, looping: false, serial: 0 },
            volume: 1,
            music_part: MusicPart::Start,
            background: None,
            music_top: 0,
            link_song: None,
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
        s[15] = u8::from(self.skip_opening);
        s[16] = self.bookmark_count as u8;
        s[17] = self.volume + 1;
        for (i, b) in self.bookmarks[..self.bookmark_count].iter().enumerate() {
            let at = 32 + BOOKMARK_LEN * i;
            s[at..at + 4].copy_from_slice(&b.line.to_le_bytes());
            s[at + 4] = b.len;
            s[at + 5..at + BOOKMARK_LEN].copy_from_slice(&b.snippet);
        }
        s
    }

    /// Take back a saved state, if it is this book's.
    pub fn restore(&mut self, s: &[u8]) {
        let version = match s.get(..4) {
            Some(m) if m == STATE_MAGIC && s.len() >= STATE_LEN => 2,
            Some(m) if m == STATE_MAGIC_1 && s.len() >= 16 => 1,
            _ => return,
        };
        if s[4..8] != self.book_id().to_le_bytes() {
            return;
        }
        let lines = self.book.line_count();
        self.top = u32::from_le_bytes([s[8], s[9], s[10], s[11]]).min(lines.saturating_sub(1));
        self.scroll = Scroll::ALL.get(usize::from(s[12])).copied().unwrap_or(Scroll::Page);
        self.scheme = usize::from(s[13]) % SCHEMES.len();
        self.bars = s[14] != 0;
        if version >= 2 {
            self.skip_opening = s[15] != 0;
            if let Some(v) = s[17].checked_sub(1).filter(|&v| v <= VOLUME_OFF) {
                self.volume = v;
            }
            self.bookmark_count = 0;
            for i in 0..usize::from(s[16]).min(MAX_BOOKMARKS) {
                let r = &s[32 + BOOKMARK_LEN * i..32 + BOOKMARK_LEN * (i + 1)];
                let line = u32::from_le_bytes([r[0], r[1], r[2], r[3]]);
                if line >= lines {
                    continue;
                }
                let mut b = Bookmark { line, len: r[4].min(SNIPPET as u8), snippet: [0; SNIPPET] };
                b.snippet.copy_from_slice(&r[5..]);
                self.bookmarks[self.bookmark_count] = b;
                self.bookmark_count += 1;
            }
        }
        if self.skip_opening {
            self.screen = Screen::Reading;
        }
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
            self.play_link(span.n);
            return;
        }
        if let Some(target) = self.book.link_target(span.n) {
            self.jump(target);
        }
    }

    /// Go to `line`, remembering where we were for B.
    fn jump(&mut self, line: u32) {
        if self.history_len == HISTORY {
            self.history.copy_within(1.., 0);
            self.history_len -= 1;
        }
        self.history[self.history_len] = self.top;
        self.history_len += 1;
        self.go(line);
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
            Screen::Bookmarks => self.bookmarks_keys(act),
            Screen::Settings => self.settings_keys(act),
        }
        self.follow_music();
        core::mem::take(&mut self.dirty)
    }

    /// What the music should be doing now.
    pub fn cue(&self) -> Cue {
        if self.volume == VOLUME_OFF {
            Cue { song: None, ..self.cue }
        } else {
            self.cue
        }
    }

    /// The player's loudness: 0 loud, 1 normal, 2 quiet.
    pub fn volume(&self) -> u8 {
        self.volume.min(2)
    }

    /// Tells the reader that the song it cued, not looping, has ended.
    pub fn song_ended(&mut self) {
        if self.link_song.take().is_some() {
            self.resume_background();
        } else {
            self.cue.song = None;
        }
    }

    fn set_cue(&mut self, song: Option<u32>, looping: bool) {
        self.cue = Cue { song, looping, serial: self.cue.serial.wrapping_add(1) };
    }

    fn resume_background(&mut self) {
        match self.background {
            Some(Some(song)) => self.set_cue(Some(song), true),
            _ => self.set_cue(None, false),
        }
    }

    /// Splash and cover songs as those screens open, then the `~mt` music
    /// for the top line. An opening song plays on into the text until the
    /// text has music of its own.
    fn follow_music(&mut self) {
        match self.screen {
            Screen::Splash(_) if self.music_part < MusicPart::Splash => {
                self.music_part = MusicPart::Splash;
                if let Some(song) = self.book.splash_song() {
                    self.set_cue(Some(song), false);
                }
            }
            Screen::Cover if self.music_part < MusicPart::Cover => {
                self.music_part = MusicPart::Cover;
                if let Some(song) = self.book.cover_song() {
                    self.set_cue(Some(song), false);
                }
            }
            Screen::Reading | Screen::Bookmarks | Screen::Settings => {
                let first = self.music_part < MusicPart::Text;
                if !first && self.top == self.music_top {
                    return;
                }
                self.music_part = MusicPart::Text;
                self.music_top = self.top;
                let background = self.book.text_song(self.top);
                let changed = if first { background.is_some() } else { background != self.background };
                self.background = background;
                if changed && self.link_song.is_none() {
                    self.resume_background();
                }
            }
            _ => {}
        }
    }

    /// A link that plays a song: plays it once, or stops it if it is
    /// playing.
    fn play_link(&mut self, song: u32) {
        if self.link_song == Some(song) && self.cue.song == Some(song) {
            self.link_song = None;
            self.resume_background();
        } else if self.book.song(song).is_some() {
            self.link_song = Some(song);
            self.set_cue(Some(song), false);
        }
    }

    fn settings_rows(&self) -> usize {
        SETTINGS.len() - usize::from(self.book.song_count() == 0)
    }

    fn open(&mut self, screen: Screen) {
        self.screen = screen;
        self.sel = 0;
        self.sel_top = 0;
        self.note = None;
        self.dirty = true;
    }

    fn close(&mut self) {
        self.screen = Screen::Reading;
        self.dirty = true;
    }

    /// Up and Down in a list of `rows` rows.
    fn choose(&mut self, act: u16, rows: usize) {
        if act & key::DOWN != 0 && self.sel + 1 < rows {
            self.sel += 1;
        }
        if act & key::UP != 0 && self.sel > 0 {
            self.sel -= 1;
        }
        if act != 0 {
            self.note = None;
            self.dirty = true;
        }
    }

    /// Rows of the bookmarks list before the bookmarks: "Go to the index"
    /// if the book has one, then "Add a bookmark here".
    fn first_mark(&self) -> usize {
        1 + usize::from(self.book.index_line().is_some())
    }

    /// What a row of the bookmarks list is.
    fn mark_row(&self, row: usize) -> MarkRow {
        let first = self.first_mark();
        match self.book.index_line() {
            Some(line) if row == 0 => MarkRow::Index(line),
            _ if row + 1 == first => MarkRow::Add,
            _ => MarkRow::Mark(row - first),
        }
    }

    fn bookmarks_keys(&mut self, act: u16) {
        if act & (key::B | key::START) != 0 {
            self.close();
            return;
        }
        self.choose(act, self.first_mark() + self.bookmark_count);
        let row = self.mark_row(self.sel);
        if act & key::A != 0 {
            let to = match row {
                MarkRow::Index(line) => Some(line),
                MarkRow::Add => {
                    self.add_bookmark();
                    None
                }
                MarkRow::Mark(i) => self.bookmarks[..self.bookmark_count].get(i).map(|b| b.line),
            };
            if let Some(line) = to {
                self.close();
                self.jump(line);
            }
        }
        if let (true, MarkRow::Mark(i)) = (act & key::SELECT != 0, row) {
            if i >= self.bookmark_count {
                return;
            }
            self.bookmarks.copy_within(i + 1..self.bookmark_count, i);
            self.bookmark_count -= 1;
            self.sel = self.sel.min(self.first_mark() + self.bookmark_count - 1);
            self.note = Some(b"Deleted");
        }
    }

    fn add_bookmark(&mut self) {
        let (top, n) = (self.top, self.bookmark_count);
        if let Some(i) = self.bookmarks[..n].iter().position(|b| b.line == top) {
            self.sel = self.first_mark() + i;
            self.note = Some(b"Already marked");
            return;
        }
        if n == MAX_BOOKMARKS {
            self.note = Some(b"Full: delete one first");
            return;
        }
        let at = self.bookmarks[..n].iter().position(|b| b.line > top).unwrap_or(n);
        let book = self.book;
        let mark = Bookmark::new(top, self.text.line(&book, top));
        self.bookmarks.copy_within(at..n, at + 1);
        self.bookmarks[at] = mark;
        self.bookmark_count += 1;
        self.sel = self.first_mark() + at;
        self.note = Some(b"Added");
    }

    fn settings_keys(&mut self, act: u16) {
        if act & (key::B | key::SELECT) != 0 {
            self.close();
            return;
        }
        self.choose(act, self.settings_rows());
        if act & (key::RIGHT | key::A) != 0 {
            self.change_setting(true);
        }
        if act & key::LEFT != 0 {
            self.change_setting(false);
        }
    }

    fn change_setting(&mut self, forward: bool) {
        match self.sel {
            0 => {
                let n = SCHEMES.len();
                self.scheme = (self.scheme + if forward { 1 } else { n - 1 }) % n;
            }
            1 => {
                self.bars = !self.bars;
                self.go(self.top);
            }
            2 => self.change_mode(forward),
            3 => self.skip_opening = !self.skip_opening,
            _ => {
                let n = VOLUMES.len() as u8;
                let was_off = self.volume == VOLUME_OFF;
                self.volume = (self.volume + if forward { 1 } else { n - 1 }) % n;
                if was_off != (self.volume == VOLUME_OFF) {
                    // Stop, or start again what was cued.
                    self.cue.serial = self.cue.serial.wrapping_add(1);
                }
            }
        }
        self.dirty = true;
    }

    fn setting_value(&self, row: usize) -> &'static [u8] {
        match row {
            0 => SCHEME_NAMES[self.scheme % SCHEME_NAMES.len()],
            1 if self.bars => b"Shown",
            1 => b"Hidden",
            2 => self.scroll.name(),
            3 if self.skip_opening => b"Skip",
            3 => b"Show",
            _ => VOLUMES[usize::from(self.volume.min(VOLUME_OFF))],
        }
    }

    fn reading(&mut self, act: u16) {
        if act & key::START != 0 {
            self.open(Screen::Bookmarks);
            return;
        }
        if act & key::SELECT != 0 {
            self.open(Screen::Settings);
            return;
        }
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
        if act & key::B != 0 {
            if self.history_len == 0 && self.cursor_mode {
                // Nothing to go back to (as after a play link): leave
                // cursor mode instead.
                self.cursor_mode = false;
                self.dirty = true;
            } else {
                self.back();
            }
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

    /// Draw the screen, which then needs no drawing until something changes.
    pub fn draw(&mut self, f: &mut Frame) {
        self.dirty = false;
        match self.screen {
            Screen::Splash(n) => self.draw_splash(n, f),
            Screen::Cover => self.draw_cover(f),
            Screen::Reading => self.draw_reading(f),
            Screen::Bookmarks => self.draw_bookmarks(f),
            Screen::Settings => self.draw_settings(f),
        }
    }

    fn draw_splash(&mut self, n: u32, f: &mut Frame) {
        f.fill(0, 0, SCREEN_W, SCREEN_H, 0);
        let Some(s) = self.book.splash(n) else { return };
        let width = s.width as usize;
        let (w, h) = (width.min(SCREEN_W as usize), (s.height as usize).min(SCREEN_H as usize));
        let (x0, y0) = ((SCREEN_W as usize - w) / 2, (SCREEN_H as usize - h) / 2);
        // Unpacked into memory first: matches read earlier output back,
        // which is slow from the screen and lost where the screen cuts the
        // picture off.
        let pixels: &[u8] = if s.lz77 {
            let len = lz77::decode(s.data, self.text.picture());
            &self.text.picture()[..len]
        } else {
            s.data
        };
        for y in 0..h {
            let Some(row) = pixels.get(2 * y * width..) else { break };
            let o = (y0 + y) * f.stride + x0;
            let Some(out) = f.px.get_mut(o..o + w) else { break };
            for (p, b) in out.iter_mut().zip(row.chunks_exact(2)) {
                *p = u16::from_le_bytes([b[0], b[1]]);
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
        let mut buf = [0u8; 12];
        let percent = number(&mut buf, self.percent(self.top), b"%");
        self.draw_bar(f, 0, book.title(), percent, s);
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

impl Reader<'_> {
    fn percent(&self, line: u32) -> u32 {
        (u64::from(line) * 100 / u64::from(self.book.line_count().max(1))) as u32
    }

    /// A bar at `y`: `left` (cut short if need be) and `right`.
    fn draw_bar(&self, f: &mut Frame, y: i32, left: &[u8], right: &[u8], s: &Scheme) {
        let bh = self.bar_height();
        let book = &self.book;
        f.fill(0, y, SCREEN_W, bh, s.bar);
        let rw = draw::width(book, right);
        draw::draw_text(book, right, f, SCREEN_W - rw - 3, y + 1, s.bar_text);
        let mut clip = Frame { px: &mut *f.px, stride: f.stride, width: SCREEN_W - rw - 8, height: y + bh };
        draw::draw_text(book, left, &mut clip, 3, y + 1, s.bar_text);
    }

    /// The rows of a list between the bars: top y and how many fit.
    fn list_area(&self, row_h: i32) -> (i32, usize) {
        let bh = self.bar_height();
        (bh, ((SCREEN_H - 2 * bh) / row_h).max(1) as usize)
    }

    /// Keep the chosen row of a list among the `rows` shown.
    fn scroll_to_sel(&mut self, rows: usize) {
        if self.sel < self.sel_top {
            self.sel_top = self.sel;
        } else if self.sel >= self.sel_top + rows {
            self.sel_top = self.sel + 1 - rows;
        }
    }

    fn draw_bookmarks(&mut self, f: &mut Frame) {
        let s = self.scheme();
        let lh = self.book.line_height() as i32;
        let bh = self.bar_height();
        let book = self.book;
        let mut buf = [0u8; 12];
        // MAX_BOOKMARKS is 20. (No slashes: some Makebook fonts draw '/'
        // as a backslash.)
        let count = number(&mut buf, self.bookmark_count as u32, b" of 20");
        self.draw_bar(f, 0, b"Bookmarks", count, &s);
        let (y0, rows) = self.list_area(lh);
        self.scroll_to_sel(rows);
        f.fill(0, y0, SCREEN_W, SCREEN_H - 2 * bh, s.paper);
        for i in 0..rows {
            let row = self.sel_top + i;
            if row >= self.first_mark() + self.bookmark_count {
                break;
            }
            let kind = self.mark_row(row);
            let y = y0 + i as i32 * lh;
            let sc = if row == self.sel { highlight(&s) } else { s };
            f.fill(0, y, SCREEN_W, lh, sc.paper);
            let line = match kind {
                MarkRow::Index(line) => line,
                MarkRow::Add => self.top,
                MarkRow::Mark(m) => self.bookmarks[m].line,
            };
            let percent = number(&mut buf, self.percent(line), b"%");
            let pw = draw::width(&book, percent);
            draw::draw_text(&book, percent, f, SCREEN_W - pw - 3, y, sc.text);
            let mut clip = Frame { px: &mut *f.px, stride: f.stride, width: SCREEN_W - pw - 12, height: SCREEN_H - bh };
            match kind {
                MarkRow::Index(_) => draw::draw_text(&book, b"Go to the index", &mut clip, 3, y, sc.text),
                MarkRow::Add => draw::draw_text(&book, b"Add a bookmark here", &mut clip, 3, y, sc.text),
                MarkRow::Mark(m) if self.bookmarks[m].len == 0 => draw::draw_text(&book, b"(picture)", &mut clip, 3, y, sc.text),
                MarkRow::Mark(m) => draw::draw_line(&book, self.bookmarks[m].snippet(), &mut clip, 3, y, 0, lh, &sc, &mut []),
            }
        }
        let hint: &[u8] = match (self.note, self.mark_row(self.sel)) {
            (Some(n), _) => n,
            (None, MarkRow::Index(_)) => b"A: go   B: back",
            (None, MarkRow::Add) => b"A: add   B: back",
            (None, MarkRow::Mark(_)) => b"A: go   Select: delete   B: back",
        };
        self.draw_bar(f, SCREEN_H - bh, hint, b"", &s);
    }

    fn draw_settings(&mut self, f: &mut Frame) {
        let s = self.scheme();
        let lh = self.book.line_height() as i32;
        let bh = self.bar_height();
        let book = self.book;
        self.draw_bar(f, 0, b"Settings", b"", &s);
        f.fill(0, bh, SCREEN_W, SCREEN_H - 2 * bh, s.paper);
        let row_h = lh.min(16) + 6;
        for (i, label) in SETTINGS[..self.settings_rows()].iter().enumerate() {
            let y = bh + 4 + i as i32 * row_h;
            let sc = if i == self.sel { highlight(&s) } else { s };
            f.fill(0, y, SCREEN_W, row_h, sc.paper);
            draw::draw_text(&book, label, f, 8, y + 3, sc.text);
            let value = self.setting_value(i);
            let vw = draw::width(&book, value);
            let x = SCREEN_W - 18 - vw;
            draw::draw_text(&book, value, f, x, y + 3, sc.text);
            if i == self.sel {
                draw::draw_text(&book, b"<", f, x - 4 - draw::width(&book, b"<"), y + 3, sc.text);
                draw::draw_text(&book, b">", f, SCREEN_W - 14, y + 3, sc.text);
            }
        }
        self.draw_bar(f, SCREEN_H - bh, b"Left, Right: change   B: back", b"", &s);
    }
}

/// The colours of a list's chosen row.
fn highlight(s: &Scheme) -> Scheme {
    Scheme { text: s.bar_text, paper: s.bar, link: s.bar_text, ..*s }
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
