//! Makebook 4.92 Game Boy (Color) books.
//!
//! The reader engine is copied whole: Makebook 4.92b's (`book.gb`, 8 banks
//! of 16 KB) or this project's ([`READER`], 2 banks); the text follows in
//! banks of sectors, then the glyphs. See `docs/formats.md` ("GB book
//! ROMs").

use crate::gba::build::{lay_out, Marker, Screen};
use crate::font::GLYPH_LEN;
use crate::{Error, Font};

/// Size of a ROM bank.
pub const BANK: usize = 0x4000;
/// Size of a sector record in a bank's table.
const RECORD_LEN: usize = 14;
/// Size of the 4.92b template.
const TEMPLATE_LEN: usize = 0x20000;
/// This project's GB reader, the template GB books are built on unless
/// Makebook's is given (`crates/reader-gb`).
pub const READER: &[u8] = include_bytes!("gb/reader.gb");
/// Where this project's GB reader is marked, and the mark: this and a
/// version digit.
const MARKER_AT: usize = 0x160;
const MARKER: &[u8; 15] = b"makebook-rs gb ";
/// From version 2, the reader takes fields of ours here: the index line
/// (`~i`) + 1, or 0, u32 LE.
const INDEX_AT: usize = 0x170;
/// ... the first splash screen's bank (u16 LE) and how many there are ...
const SPLASH_AT: usize = 0x174;
/// ... the link table's first bank and how many links (u16 LE each): each
/// link's target line (u32 LE, or 0xFFFFFFFF), 4096 to a bank ...
const LINKS_AT: usize = 0x178;
const LINKS_PER_BANK: usize = BANK / 4;
/// ... and the scroll bar's labels here, each a length and its bytes as in
/// a line (none: a 0, for the reader's English).
const LABELS_AT: usize = 0x180;
/// From version 3: the pictures' directory bank and how many entries it has
/// (u16 LE each). An entry is 8 bytes: the picture's bank (u16 LE), its
/// address there (u16 LE), its first screen column, how many columns, and its
/// height (u16 LE). A picture is its columns' bytes, each column `height`
/// bytes from the top; a picture never crosses a bank.
const PICTURES_AT: usize = 0x17C;
const LABELS_LEN: usize = 0x80;
/// A splash screen in its bank: frames to show it (u16 LE, 0: until a
/// button), 14 zeros, then the screen's 360 tiles (2 bits a pixel) in the
/// reader's order: the top half's 180, column by column, then the bottom
/// half's. Two to a bank.
const SPLASH_TILES: usize = 360 * 16;
const SPLASH_LEN: usize = 16 + SPLASH_TILES;

/// Whether a GB ROM is this project's reader (or a book built on it).
pub fn is_ours(rom: &[u8]) -> bool {
    rom.get(MARKER_AT..MARKER_AT + MARKER.len()) == Some(MARKER)
}

/// The version of our reader in a ROM (0 if it isn't ours).
fn our_version(rom: &[u8]) -> u8 {
    if is_ours(rom) { rom.get(MARKER_AT + MARKER.len()).map_or(0, |d| d.wrapping_sub(b'0')) } else { 0 }
}
/// Most banks Makebook writes (MBC5's 8 MB).
const MAX_BANKS: usize = 0x200;
/// Sector limits: bytes, lines; and where a bank stops taking lines.
const SECTOR_BYTES: usize = 0xF80;
const SECTOR_LINES: u16 = 99;
const BANK_FILL: usize = 0x3F00;
/// A bank takes another sector while more than this is free.
const BANK_ROOM: usize = 200;
/// Glyph bytes per font bank (496 records); 16 zero bytes follow.
const FONT_BANK_BYTES: usize = 0x3FF0;

/// The GB's line limits, from the screen width as on the GBA.
pub(crate) const GB_SCREEN: Screen = Screen { width: 160, wrap: 158, cut: 159, hyphen_from: 150 };

/// Scroll-bar languages by their header value, as Makebook's dialog lists
/// them.
pub const SCROLL_LANGUAGES: [&str; 21] = [
    "English", "Finnish", "German", "French", "Swedish", "Italian", "Dutch", "Danish", "Norwegian", "Spanish",
    "Portuguese", "Catalan", "Korean", "Chinese", "Polish", "Russian", "Greek", "Icelandic", "Icons", "Japanese",
    "Hebrew",
];

/// The scroll bar's labels in each language, for this project's reader:
/// Line, Page, Chapter, Volume. English is the reader's own. Hebrew is in
/// visual order (reversed). Icons are drawn: see [`icon`].
const SCROLL_LABELS: [[&str; 4]; 21] = [
    ["Line", "Page", "Chap", "Vol"],
    ["Rivi", "Sivu", "Luku", "Osa"],
    ["Zeile", "Seite", "Kap.", "Band"],
    ["Ligne", "Page", "Chap.", "Vol."],
    ["Rad", "Sida", "Kap.", "Del"],
    ["Riga", "Pag.", "Cap.", "Vol."],
    ["Regel", "Pag.", "Hfst.", "Deel"],
    ["Linje", "Side", "Kap.", "Bind"],
    ["Linje", "Side", "Kap.", "Bind"],
    ["Línea", "Pág.", "Cap.", "Vol."],
    ["Linha", "Pág.", "Cap.", "Vol."],
    ["Línia", "Pàg.", "Cap.", "Vol."],
    ["줄", "쪽", "장", "권"],
    ["行", "页", "章", "卷"],
    ["Wiersz", "Str.", "Rozdz.", "Tom"],
    ["Строка", "Стр.", "Гл.", "Том"],
    ["Γραμμή", "Σελ.", "Κεφ.", "Τόμ."],
    ["Lína", "Síða", "Kafli", "Bindi"],
    ["", "", "", ""],
    ["行", "頁", "章", "巻"],
    ["הרוש", "דומע", "קרפ", "ךרכ"],
];
const ICONS: usize = 18;

/// The Icons language's pictures, 7 rows standing on the font's baseline:
/// a ruled line, a page, a bookmark, a stack of books.
fn icon(n: usize, font: &Font) -> crate::font::Glyph {
    const PICTURES: [[&str; 7]; 4] = [
        ["", "", "#.....#", "#######", "#.....#", "", ""],
        ["#####", "#...##", "#....#", "#....#", "#....#", "#....#", "######"],
        ["#####", "#####", "#####", "#####", "#####", "##.##", "#...#"],
        ["#######", "#.....#", "#######", "#.....#", "#######", "#.....#", "#######"],
    ];
    let bottom = usize::from(crate::style::baseline(font).unwrap_or(font.height.saturating_sub(2)).max(6)).min(15);
    let mut g = crate::font::Glyph { width: 9, ..Default::default() };
    for (i, row) in PICTURES[n].iter().enumerate() {
        let bits = row.bytes().enumerate().filter(|&(_, c)| c == b'#').fold(0u16, |a, (x, _)| a | (0x8000 >> x));
        g.rows[bottom + i - 6] = bits;
    }
    g
}

/// The scroll bar's labels for this project's reader (`LABELS_AT`): the
/// language's, or `custom`; none for English. Falls back to English, with
/// a warning, when the fonts lack a character.
fn bar_labels(layout: &mut crate::gba::build::Layout<'_>, font: &Font, opts: &Options) -> Result<Vec<u8>, Error> {
    let lang = usize::from(opts.scroll_language);
    let words: Vec<String> = match &opts.scroll_labels {
        Some(custom) => custom.to_vec(),
        None if lang == 0 || lang >= SCROLL_LABELS.len() => return Ok(vec![0]),
        None => SCROLL_LABELS[lang].iter().map(|w| w.to_string()).collect(),
    };
    let fonts = crate::style::Fonts::new(font, &opts.typesetting);
    let has = |c: char| c == ' ' || fonts.base_glyph(c).is_some();
    if opts.scroll_labels.is_some() || lang != ICONS {
        if let Some(c) = words.iter().flat_map(|w| w.chars()).find(|&c| !has(c)) {
            layout.warnings.push(format!("no font has {c:?} for the scroll bar's labels: they are in English"));
            return Ok(vec![0]);
        }
    }
    let mut out = Vec::new();
    let mut width = 0u32;
    for (n, w) in words.iter().enumerate() {
        let mut bytes = Vec::new();
        if opts.scroll_labels.is_none() && lang == ICONS {
            let g = icon(n, font);
            width += u32::from(g.width);
            layout.glyphs.drawn(g, &mut bytes)?;
        } else {
            for c in w.chars() {
                // A fallback glyph moved onto the font's baseline can lose
                // its top rows (16-pixel CJK in a 10-pixel font): take it
                // as it is, moved to the top, as the bar has room for it.
                let whole = fonts
                    .cut_off(c)
                    .then(|| opts.typesetting.fallback_fonts.iter().find_map(|f| f.glyph(c).filter(|g| g.rows.iter().any(|&r| r != 0)).copied()))
                    .flatten();
                match whole {
                    Some(mut g) => {
                        let top = g.rows.iter().position(|&r| r != 0).unwrap_or(0);
                        g.rows.rotate_left(top);
                        width += u32::from(g.width);
                        layout.glyphs.drawn(g, &mut bytes)?;
                    }
                    None => {
                        width += u32::from(fonts.glyph(c).width);
                        layout.glyphs.encode(c, &mut bytes)?;
                    }
                }
            }
        }
        out.push(bytes.len() as u8);
        out.extend(bytes);
    }
    if out.len() > LABELS_LEN || out[0] == 0 {
        return Err(Error::Format("the scroll bar's labels are too long (or the first is empty)".into()));
    }
    // The bar: 3 pixels, each label and 6, then "100%" and 3.
    let percent: u32 = "100%".chars().map(|c| u32::from(fonts.glyph(c).width)).sum();
    let need = 3 + width + 6 * 4 + percent + 3;
    if need > 160 {
        layout.warnings.push(format!("the scroll bar's labels may not fit: {need} pixels of 160 with all four shown"));
    }
    Ok(out)
}

/// A splash screen as the reader takes it (see `SPLASH_LEN`): the picture
/// centred on black, in four greys (dithered).
fn splash_screen(s: &crate::gba::build::Splash) -> Vec<u8> {
    const W: usize = 160;
    const H: usize = 144;
    let img = &s.image;
    let (w, h) = (img.width as usize, img.height as usize);
    let (x0, y0) = ((W - w.min(W)) / 2, (H - h.min(H)) / 2);
    // Lightness 0-255, then 0 (white) to 3 (black), spreading the error
    // (Floyd–Steinberg).
    let mut light = vec![0f32; W * H];
    for y in 0..h.min(H) {
        for x in 0..w.min(W) {
            let (r, g, b) = img.rgb[y * w + x];
            light[(y0 + y) * W + x0 + x] = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
        }
    }
    let mut shade = vec![0u8; W * H];
    for y in 0..H {
        for x in 0..W {
            let v = light[y * W + x].clamp(0.0, 255.0);
            let level = ((255.0 - v) / 85.0).round().clamp(0.0, 3.0);
            shade[y * W + x] = level as u8;
            let err = v - (255.0 - level * 85.0);
            let mut spread = |dx: isize, dy: usize, k: f32| {
                let nx = x as isize + dx;
                if (0..W as isize).contains(&nx) && y + dy < H {
                    light[(y + dy) * W + nx as usize] += err * k;
                }
            };
            spread(1, 0, 7.0 / 16.0);
            spread(-1, 1, 3.0 / 16.0);
            spread(0, 1, 5.0 / 16.0);
            spread(1, 1, 1.0 / 16.0);
        }
    }
    let mut out = vec![0u8; 16];
    out[..2].copy_from_slice(&s.frames.to_le_bytes());
    for half in 0..2 {
        for col in 0..20 {
            for row in 0..9 {
                for py in 0..8 {
                    let y = half * 72 + row * 8 + py;
                    let (mut p0, mut p1) = (0u8, 0u8);
                    for px in 0..8 {
                        let v = shade[y * W + col * 8 + px];
                        p0 |= (v & 1) << (7 - px);
                        p1 |= (v >> 1) << (7 - px);
                    }
                    out.extend([p0, p1]);
                }
            }
        }
    }
    debug_assert_eq!(out.len(), SPLASH_LEN);
    out
}

/// One sector record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sector {
    pub number: u16,
    /// Offset in its bank.
    pub offset: u16,
    pub length: u16,
    /// Lines, including the two title rows in sector 1.
    pub lines: u16,
    /// Chapter number in the volume, with 0x8000 for a new chapter and
    /// 0x4000 for a new volume.
    pub chapter: u16,
    /// Number of the sector's first text line (title rows don't count).
    pub first_line: u32,
}

/// A GB book ROM made by Makebook 4.92.
pub struct Book<'a> {
    rom: &'a [u8],
}

fn bad(what: impl Into<String>) -> Error {
    Error::Format(what.into())
}

impl<'a> Book<'a> {
    pub fn new(rom: &'a [u8]) -> Result<Self, Error> {
        if rom.len() < 3 * BANK || rom.len() % BANK != 0 {
            return Err(bad("not a GB book: wrong size"));
        }
        let b = Book { rom };
        if b.first_text_bank() == 0 || b.first_text_bank() * BANK >= rom.len() {
            return Err(bad("not a Makebook 4.92 GB book"));
        }
        Ok(b)
    }

    fn u16_at(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.rom[at], self.rom[at + 1]])
    }

    pub fn first_text_bank(&self) -> usize {
        usize::from(self.u16_at(0x153))
    }

    pub fn font_bank(&self) -> usize {
        usize::from(self.u16_at(0x155))
    }

    pub fn line_count(&self) -> u32 {
        u32::from_le_bytes(self.rom[0x15C..0x160].try_into().unwrap())
    }

    /// The text banks with their sector records.
    pub fn banks(&self) -> Result<Vec<(usize, Vec<Sector>)>, Error> {
        let mut out = Vec::new();
        let mut bank = self.first_text_bank();
        loop {
            if bank * BANK >= self.rom.len() {
                return Err(bad("sector tables run past the end of the ROM"));
            }
            let base = bank * BANK;
            let mut recs = Vec::new();
            let mut at = base;
            let end = loop {
                let n = self.u16_at(at);
                if n == 0 || n == 0xFFFF {
                    break n;
                }
                let r = &self.rom[at..at + RECORD_LEN];
                let w = |i: usize| u16::from_le_bytes([r[i], r[i + 1]]);
                recs.push(Sector {
                    number: n,
                    offset: w(2),
                    length: w(4),
                    lines: w(6),
                    chapter: w(8),
                    first_line: u32::from_le_bytes(r[10..14].try_into().unwrap()),
                });
                at += RECORD_LEN;
                if at + RECORD_LEN > base + BANK {
                    return Err(bad("sector table fills its bank"));
                }
            };
            // Banks 0x20, 0x40 and 0x60 are skipped (left empty).
            if !recs.is_empty() || end == 0xFFFF {
                out.push((bank, recs));
            }
            if end == 0xFFFF {
                return Ok(out);
            }
            bank += 1;
        }
    }

    /// Every line, title rows first, as (sector, bytes).
    pub fn lines(&self) -> Result<Vec<(u16, Vec<u8>)>, Error> {
        let mut out = Vec::new();
        for (bank, recs) in self.banks()? {
            for s in recs {
                let mut p = bank * BANK + usize::from(s.offset);
                let end = p + usize::from(s.length);
                let mut n = 0;
                while p < end {
                    let len = usize::from(self.rom[p]);
                    let line = self.rom.get(p + 1..p + 1 + len).ok_or_else(|| bad("line past the end"))?;
                    out.push((s.number, line.to_vec()));
                    p += 1 + len;
                    n += 1;
                }
                if p != end || n != s.lines {
                    return Err(bad(format!("sector {} doesn't hold {} lines", s.number, s.lines)));
                }
            }
        }
        Ok(out)
    }
}

/// Settings for a GB book. Defaults match Makebook's.
#[derive(Clone, Debug)]
pub struct Options {
    /// Cartridge header title (up to 15 characters, stored in capitals).
    pub cart_title: String,
    /// The two title rows at the start of the book.
    pub title1: String,
    pub title2: String,
    /// Paragraph indent in pixels.
    pub indent: u8,
    pub newlines_per_paragraph: usize,
    pub base_dir: std::path::PathBuf,
    /// Cartridge type and RAM size bytes (MBC5 + RAM + battery, 8 KB).
    pub cart_type: u8,
    pub ram_size: u8,
    /// Language of the reader's scroll bar (header 0x150): see
    /// [`SCROLL_LANGUAGES`].
    pub scroll_language: u8,
    /// The scroll bar's four labels (Line, Page, Chapter, Volume) on this
    /// project's reader, in place of the language's.
    pub scroll_labels: Option<[String; 4]>,
    /// Makebook's "Splash Count" (header 0x15B), 0–9.
    pub splash_count: u8,
    /// Pictures shown in turn when the book starts, before its cover, each
    /// at most 160×144, in four greys. This project's reader only.
    pub splashes: Vec<crate::gba::build::Splash>,
    /// How the text is laid out: see
    /// [`crate::gba::build::Options::writing`].
    pub writing: crate::Writing,
    /// What we add to Makebook's typesetting: see
    /// [`crate::Typesetting`].
    pub typesetting: crate::Typesetting,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            cart_title: String::new(),
            title1: String::new(),
            title2: String::new(),
            indent: 13,
            newlines_per_paragraph: 2,
            base_dir: ".".into(),
            cart_type: 0x1B,
            ram_size: 0x01,
            scroll_language: 0,
            scroll_labels: None,
            splash_count: 3,
            splashes: Vec::new(),
            writing: crate::Writing::Western,
            typesetting: Default::default(),
        }
    }
}

/// The result of building.
pub struct Built {
    pub rom: Vec<u8>,
    /// Text lines (without the title rows).
    pub lines: Vec<Vec<u8>>,
    pub warnings: Vec<String>,
    /// The characters numbered `80 00`, `80 01`, … in the book.
    pub glyphs: Vec<char>,
    /// How many glyphs beyond ASCII the reader takes.
    pub glyph_limit: usize,
}

enum Token<'l> {
    Marker(Marker),
    Line(&'l [u8]),
    End,
}

/// Fills banks with sectors as Makebook's `FillBank` does.
struct Filler<'l> {
    tokens: std::iter::Peekable<std::vec::IntoIter<Token<'l>>>,
    titles: [Vec<u8>; 2],
    /// Makebook builds each bank's sectors in a stack buffer it never
    /// clears, and copies the buffer out whole: the rest of a bank holds
    /// whatever an earlier bank left there, or uninitialized memory. Ours
    /// starts out zeroed.
    temp: Vec<u8>,
    sector: u16,
    /// −1 until the first line.
    chapter: i32,
    new_chapter: bool,
    new_volume: bool,
    line: u32,
}

impl Filler<'_> {
    /// Fill one bank; false when the text is done.
    fn bank(&mut self, out: &mut [u8]) -> bool {
        let mut table: Vec<u8> = Vec::new();
        let mut at = 0usize;
        let mut more = true;
        loop {
            let start = at;
            let mut lines = 0u16;
            let mut end = false;
            let (mut chapter_mark, mut volume_mark) = (false, false);
            if self.sector == 1 {
                for t in &self.titles {
                    self.temp[at] = t.len() as u8;
                    self.temp[at + 1..at + 1 + t.len()].copy_from_slice(t);
                    at += 1 + t.len();
                    lines += 1;
                }
            }
            let first_line = self.line;
            loop {
                match self.tokens.next().unwrap_or(Token::End) {
                    Token::End => {
                        if lines == 0 {
                            self.temp[at] = 0;
                            at += 1;
                            lines = 1;
                            self.line += 1;
                        }
                        more = false;
                        end = true;
                    }
                    Token::Marker(Marker::Chapter) => {
                        if self.chapter == -1 {
                            self.new_chapter = true;
                            self.chapter = 1;
                        } else {
                            end = true;
                            chapter_mark = true;
                        }
                    }
                    Token::Marker(Marker::Volume) => {
                        if self.chapter == -1 {
                            self.new_volume = true;
                            self.chapter = 1;
                        } else {
                            self.chapter = 0;
                            end = true;
                            volume_mark = true;
                        }
                    }
                    Token::Line(l) => {
                        if self.chapter == -1 {
                            self.chapter = 0;
                        }
                        self.temp[at] = l.len() as u8;
                        self.temp[at + 1..at + 1 + l.len()].copy_from_slice(l);
                        at += 1 + l.len();
                        lines += 1;
                        self.line += 1;
                    }
                }
                if !(at - start < SECTOR_BYTES && lines < SECTOR_LINES && more && !end && at < BANK_FILL) {
                    break;
                }
            }
            if lines > 0 {
                let ch = self.chapter as u16;
                let flags = if self.new_chapter { 0x8000 } else { 0 } | if self.new_volume { 0x4000 } else { 0 };
                table.extend(self.sector.to_le_bytes());
                table.extend((start as u16).to_le_bytes());
                table.extend(((at - start) as u16).to_le_bytes());
                table.extend(lines.to_le_bytes());
                table.extend((ch | flags).to_le_bytes());
                table.extend(first_line.to_le_bytes());
                self.sector += 1;
                self.new_chapter = false;
                self.new_volume = false;
            }
            if chapter_mark {
                self.new_chapter = true;
                self.chapter += 1;
            }
            if volume_mark {
                self.chapter = 0;
                self.new_volume = true;
            }
            if !more || (BANK - table.len()).saturating_sub(at) <= BANK_ROOM {
                break;
            }
        }
        let term = if more { 0x00 } else { 0xFF };
        table.extend([term, term]);
        let data_at = (table.len() + 0x20) & 0xFFF0;
        let records = table.len() - 2;
        for r in table[..records].chunks_exact_mut(RECORD_LEN) {
            let off = u16::from_le_bytes([r[2], r[3]]) + data_at as u16;
            r[2..4].copy_from_slice(&off.to_le_bytes());
        }
        out[..table.len()].copy_from_slice(&table);
        out[data_at..].copy_from_slice(&self.temp[..BANK - data_at]);
        more
    }
}

fn encode_row(glyphs: &mut crate::gba::build::Glyphs, s: &str) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    for c in s.chars() {
        glyphs.encode(c, &mut out)?;
    }
    if out.len() > 255 {
        return Err(bad(format!("title row {s:?} is too long")));
    }
    Ok(out)
}

/// The rows of a glyph this project's GB reader draws: the line height
/// (header 0x152, or the font's height if 0), at most 16, as it works it
/// out.
fn glyph_rows(font: &Font) -> usize {
    let height = usize::from(font.height.min(16));
    let line = match usize::from(font.height.wrapping_add(font.reserved[0])) {
        0 => height,
        l => l.min(64),
    };
    line.min(16)
}

/// A bank of glyphs for this project's GB reader (version 4), glyph
/// `first + i` being `records[i]` (33-byte font records): at 0x4000 + 32 ×
/// glyph its 16 rows, two bytes each; at 0x6000 + glyph how far it moves the
/// pen (0 for a combining glyph); then, for the first `rows` rows, at 0x6100
/// how many rows from the first with pixels to the last (0 if none), at
/// 0x6200 the first, and at 0x6300 and 0x6400 its left and right bytes ORed
/// down them.
fn glyph_page(records: &[[u8; GLYPH_LEN]], first: usize, rows: usize) -> Vec<u8> {
    let mut bank = vec![0u8; BANK];
    for (i, r) in records.iter().enumerate() {
        let g = first + i;
        bank[g * 32..g * 32 + 32].copy_from_slice(&r[1..]);
        bank[0x2000 + g] = if r[0] & 0x80 != 0 { 0 } else { r[0] & 0x1F };
        let row = |y: usize| [r[1 + 2 * y], r[2 + 2 * y]];
        let inked: Vec<usize> = (0..rows).filter(|&y| row(y) != [0, 0]).collect();
        if let (Some(&top), Some(&last)) = (inked.first(), inked.last()) {
            bank[0x2100 + g] = (last - top + 1) as u8;
            bank[0x2200 + g] = top as u8;
        }
        bank[0x2300 + g] = (0..rows).fold(0, |a, y| a | row(y)[0]);
        bank[0x2400 + g] = (0..rows).fold(0, |a, y| a | row(y)[1]);
    }
    bank
}

/// Build a GB book ROM from source text.
pub fn build(template: &[u8], font: &Font, source: &str, opts: &Options) -> Result<Built, Error> {
    if template.len() != TEMPLATE_LEN && !(is_ours(template) && template.len() % BANK == 0) {
        return Err(Error::Unsupported(format!(
            "template is {} bytes; only the Makebook 4.92b book.gb ({TEMPLATE_LEN} bytes) or this project's GB reader is supported",
            template.len()
        )));
    }
    if !opts.splashes.is_empty() && our_version(template) < 2 {
        return Err(Error::Unsupported("splash screens need this project's GB reader, not Makebook's template".into()));
    }
    if opts.splashes.len() > 255 {
        return Err(Error::Format("at most 255 splash screens".into()));
    }
    for s in &opts.splashes {
        if s.image.width > 160 || s.image.height > 144 {
            return Err(Error::Format(format!("a splash screen is {}×{}; the GB screen is 160×144", s.image.width, s.image.height)));
        }
    }
    let mut layout = lay_out(font, source, opts.newlines_per_paragraph, opts.indent, &opts.base_dir, GB_SCREEN, true, our_version(template), opts.writing, &opts.typesetting, Default::default())?;
    if layout.link_names.len() > usize::from(u16::MAX) {
        return Err(Error::Format("more than 65535 links".into()));
    }
    let titles = [encode_row(&mut layout.glyphs, &opts.title1)?, encode_row(&mut layout.glyphs, &opts.title2)?];
    let labels = if our_version(template) >= 2 { bar_labels(&mut layout, font, opts)? } else { Vec::new() };

    // Tokens as Makebook's line reader hands them out: markers before the
    // line they start.
    let mut tokens = Vec::new();
    let mut markers = layout.markers.iter().peekable();
    for (n, l) in layout.lines.iter().enumerate() {
        while let Some(&(_, m)) = markers.next_if(|(at, _)| *at as usize <= n) {
            tokens.push(Token::Marker(m));
        }
        tokens.push(Token::Line(l));
    }
    for &(_, m) in markers {
        tokens.push(Token::Marker(m));
    }
    let mut filler = Filler {
        tokens: tokens.into_iter().peekable(),
        titles,
        temp: vec![0; BANK],
        sector: 1,
        chapter: -1,
        new_chapter: false,
        new_volume: false,
        line: 0,
    };

    let mut rom = template.to_vec();
    let first_bank = rom.len() / BANK;
    let mut more = true;
    while more {
        let bank = rom.len() / BANK;
        if bank == MAX_BANKS {
            return Err(Error::Format("the book doesn't fit in 8 MB".into()));
        }
        let mut buf = vec![0u8; BANK];
        // MBC1 can't reach banks 0x20, 0x40 and 0x60; Makebook leaves them
        // empty.
        if !matches!(bank, 0x20 | 0x40 | 0x60) {
            more = filler.bank(&mut buf);
        }
        rom.extend(buf);
    }

    // Glyphs: ASCII 0x20–0x7F, then the other characters.
    let mut records: Vec<[u8; GLYPH_LEN]> = Vec::new();
    for c in (0x20u8..=0x7F).map(char::from) {
        records.push(font.glyph(c).copied().unwrap_or_default().record());
    }
    let fonts = crate::style::Fonts::new(font, &opts.typesetting);
    for (n, &c) in layout.glyphs.extra.iter().enumerate() {
        records.push(match (layout.glyphs.tiles.get(&(n as u16)), layout.glyphs.drawn.get(&(n as u16))) {
            (Some(bits), _) => {
                let mut r = [0; GLYPH_LEN];
                r[0] = 16;
                r[1..].copy_from_slice(bits);
                r
            }
            (None, Some(g)) => g.record(),
            (None, None) => fonts.glyph(c).record(),
        });
    }
    let font_bank = if our_version(template) >= 4 {
        // A bank a page (see glyph_page), in banks one after another,
        // none a multiple of 0x20.
        let pages = (records.len() - 0x60).div_ceil(0x100) + 1;
        while (rom.len() / BANK..rom.len() / BANK + pages).any(|b| b % 0x20 == 0) {
            rom.extend(vec![0u8; BANK]);
        }
        let first = rom.len() / BANK;
        let rows = glyph_rows(font);
        rom.extend(glyph_page(&records[..0x60], 0x20, rows));
        for page in records[0x60..].chunks(0x100) {
            rom.extend(glyph_page(page, 0, rows));
        }
        first
    } else {
        // 0x3FF0 bytes a bank, skipping banks that are multiples of 0x20.
        let glyph_bytes = records.concat();
        let font_banks = glyph_bytes.len() / FONT_BANK_BYTES + 1;
        let mut font_bank = 0;
        for i in 0..font_banks {
            if (rom.len() / BANK) % 0x20 == 0 {
                rom.extend(vec![0u8; BANK]);
            }
            if i == 0 {
                font_bank = rom.len() / BANK;
            }
            let mut buf = vec![0u8; BANK];
            let part = &glyph_bytes[(i * FONT_BANK_BYTES).min(glyph_bytes.len())..((i + 1) * FONT_BANK_BYTES).min(glyph_bytes.len())];
            buf[..part.len()].copy_from_slice(part);
            rom.extend(buf);
        }
        font_bank
    };
    // Splash screens, two to a bank, skipping banks that are multiples of
    // 0x20 as the glyphs do.
    let mut splash_bank = 0;
    for pair in opts.splashes.chunks(2) {
        if (rom.len() / BANK) % 0x20 == 0 {
            rom.extend(vec![0u8; BANK]);
        }
        if splash_bank == 0 {
            splash_bank = rom.len() / BANK;
        }
        let mut buf = vec![0u8; BANK];
        for (i, s) in pair.iter().enumerate() {
            buf[i * SPLASH_LEN..(i + 1) * SPLASH_LEN].copy_from_slice(&splash_screen(s));
        }
        rom.extend(buf);
    }
    // The link table, likewise.
    let mut link_bank = 0;
    for chunk in layout.link_names.chunks(LINKS_PER_BANK) {
        if (rom.len() / BANK) % 0x20 == 0 {
            rom.extend(vec![0u8; BANK]);
        }
        if link_bank == 0 {
            link_bank = rom.len() / BANK;
        }
        let mut buf = vec![0u8; BANK];
        for (entry, name) in buf.chunks_exact_mut(4).zip(chunk) {
            entry.copy_from_slice(&layout.targets.get(name).copied().unwrap_or(u32::MAX).to_le_bytes());
        }
        rom.extend(buf);
    }
    for name in &layout.link_names {
        if !layout.targets.contains_key(name) {
            layout.warnings.push(format!("link to missing target {name:?}"));
        }
    }
    // Pictures: the directory, then the pictures packed into banks.
    let mut picture_bank = 0;
    if !layout.gb_pictures.is_empty() {
        let skip = |rom: &mut Vec<u8>| {
            if (rom.len() / BANK) % 0x20 == 0 {
                rom.extend(vec![0u8; BANK]);
            }
        };
        skip(&mut rom);
        picture_bank = rom.len() / BANK;
        rom.extend(vec![0u8; BANK]);
        let mut dir = vec![0u8; BANK];
        let mut buf: Vec<u8> = Vec::new();
        let mut bank = 0;
        for (n, p) in layout.gb_pictures.iter().enumerate() {
            if bank == 0 || buf.len() + p.data.len() > BANK {
                if bank != 0 {
                    buf.resize(BANK, 0);
                    rom.extend(std::mem::take(&mut buf));
                }
                skip(&mut rom);
                bank = rom.len() / BANK;
            }
            let e = &mut dir[n * 8..n * 8 + 8];
            e[..2].copy_from_slice(&(bank as u16).to_le_bytes());
            e[2..4].copy_from_slice(&(0x4000 + buf.len() as u16).to_le_bytes());
            e[4] = p.first_column;
            e[5] = p.columns;
            e[6..].copy_from_slice(&p.height.to_le_bytes());
            buf.extend(&p.data);
        }
        buf.resize(BANK, 0);
        rom.extend(buf);
        rom[picture_bank * BANK..(picture_bank + 1) * BANK].copy_from_slice(&dir);
    }
    rom.resize((rom.len() / BANK).next_power_of_two() * BANK, 0);
    if rom.len() > MAX_BANKS * BANK {
        return Err(Error::Format("the book doesn't fit in 8 MB".into()));
    }

    // Header.
    let mut title = [0u8; 15];
    for (t, c) in title.iter_mut().zip(crate::codepage::encode_cp1252(&opts.cart_title)) {
        // Makebook capitalizes with the C library's `toupper` on signed
        // characters; a byte of 0x80 or more comes out 0x80 lower (seen
        // for ’, 0x92 → 0x12).
        *t = if c >= 0x80 { c - 0x80 } else { c.to_ascii_uppercase() };
    }
    rom[0x134..0x143].copy_from_slice(&title);
    rom[0x147] = opts.cart_type;
    rom[0x148] = (rom.len() / 0x8000).trailing_zeros() as u8;
    rom[0x149] = opts.ram_size;
    rom[0x150] = opts.scroll_language;
    rom[0x151] = font.height;
    // Makebook adds font header byte 10 (0 in every known font; probably
    // extra space between lines).
    rom[0x152] = font.height.wrapping_add(font.reserved[0]);
    rom[0x153..0x155].copy_from_slice(&(first_bank as u16).to_le_bytes());
    rom[0x155..0x157].copy_from_slice(&(font_bank as u16).to_le_bytes());
    rom[0x157..0x15B].copy_from_slice(&[1, 0, 2, 0]);
    rom[0x15B] = opts.splash_count;
    rom[0x15C..0x160].copy_from_slice(&filler.line.to_le_bytes());
    if our_version(&rom) >= 2 {
        rom[INDEX_AT..INDEX_AT + 4].copy_from_slice(&layout.index_line.map_or(0, |l| l + 1).to_le_bytes());
        rom[SPLASH_AT..SPLASH_AT + 2].copy_from_slice(&(splash_bank as u16).to_le_bytes());
        rom[SPLASH_AT + 2] = opts.splashes.len() as u8;
        rom[LINKS_AT..LINKS_AT + 2].copy_from_slice(&(link_bank as u16).to_le_bytes());
        rom[LINKS_AT + 2..LINKS_AT + 4].copy_from_slice(&(layout.link_names.len() as u16).to_le_bytes());
        rom[LABELS_AT..LABELS_AT + LABELS_LEN].fill(0);
        rom[LABELS_AT..LABELS_AT + labels.len()].copy_from_slice(&labels);
    }
    if our_version(&rom) >= 3 {
        rom[PICTURES_AT..PICTURES_AT + 2].copy_from_slice(&(picture_bank as u16).to_le_bytes());
        rom[PICTURES_AT + 2..PICTURES_AT + 4].copy_from_slice(&(layout.gb_pictures.len() as u16).to_le_bytes());
    }
    let sum = rom[0x134..0x14D].iter().fold(0x19u8, |a, &b| a.wrapping_add(b));
    rom[0x14D] = sum.wrapping_neg();
    rom[0x14E] = 0;
    rom[0x14F] = 0;
    let total = rom.iter().fold(0u16, |a, &b| a.wrapping_add(u16::from(b)));
    rom[0x14E..0x150].copy_from_slice(&total.to_be_bytes());

    Ok(Built { rom, lines: layout.lines, warnings: layout.warnings, glyph_limit: layout.glyphs.limit, glyphs: layout.glyphs.extra })
}
