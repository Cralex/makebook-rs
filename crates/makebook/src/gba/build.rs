//! Build a GBA book from source text, the way Makebook 4.92 does.
//!
//! The reader engine is not part of this crate: [`build`] takes the
//! template ROM (`book.gba` from a Makebook 4.92b installation) and appends
//! the book data to it. See `docs/formats.md` for every rule used here.

use std::collections::HashMap;
use std::path::PathBuf;

use super::compress::compress;
use super::{ROM_BASE, TABLE};
use crate::font::{Font, Glyph};
use crate::midi::{self, Song};

use crate::style::{self, Fonts};
use crate::{Error, Writing};

mod cjk;

/// Line widths for a screen.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Screen {
    /// Screen width, for centring pictures.
    pub width: u32,
    /// Where line wrapping stops: a word fits if the line then ends at
    /// x ≤ `wrap` (one more on an indented first line).
    pub wrap: u32,
    /// Makebook's word reader cuts words at this width (see `Layout::cut`).
    pub cut: u32,
    /// ... adding a hyphen from this width on.
    pub hyphen_from: u32,
}

/// The GBA's limits. Makebook 4.92b's word reader cuts at the screen width
/// − 1 and hyphenates from the screen width − 10.
pub(crate) const GBA_SCREEN: Screen = Screen { width: 240, wrap: 238, cut: 239, hyphen_from: 230 };
/// How far past the wrap limit a wrapped line's trailing space may reach
/// and still be kept. (Being confirmed against sample books.)
const SPACE_SLACK: u32 = 0;
/// Largest decompressed size of a text block.
const BLOCK_LIMIT: usize = 4096;
/// Lines per entry of the line lookup table.
const LOOKUP_STEP: usize = 16;
/// File offset where the book data starts in the 4.92b template.
const TEMPLATE_LEN: usize = 0x1FC0E;
/// Length of the instrument table at the start of `midiinst.dat`; the
/// samples follow (+0x8C).
const INSTRUMENT_TABLE_LEN: usize = 0x2B8;

/// Settings for a book. Defaults match Makebook's.
#[derive(Clone, Debug)]
pub struct Options {
    /// Cartridge header title (up to 12 ASCII characters).
    pub cart_title: String,
    /// Title shown by the reader (length-prefixed, up to 255 bytes).
    pub title: String,
    /// Author line shown by the reader.
    pub author: String,
    /// Name written to the user name field (Makebook writes the Windows or
    /// registered user name). Empty by default.
    pub user_name: String,
    /// Paragraph indent in pixels (`01 xx` at the start of a paragraph).
    pub indent: u8,
    /// Newlines that end a paragraph (Makebook: 2 by default, or 1). Fewer
    /// newlines are spaces; each newline beyond this adds a blank line.
    pub newlines_per_paragraph: usize,
    /// Pad the ROM with zeros to a power of two ("fix size").
    pub pad_to_power_of_two: bool,
    /// Compress the text ("Compress text", on by default). Off, every
    /// block is stored as it is.
    pub compress_text: bool,
    /// Folder that picture and song paths in the text are relative to.
    pub base_dir: PathBuf,
    /// How songs are converted: as Makebook does (the default), or without
    /// its bugs.
    pub midi: midi::Conversion,
    /// Makebook's `midiinst.dat` (instrument table and samples), added to
    /// books with songs on Makebook's template. This project's reader
    /// doesn't need it.
    pub instruments: Option<Vec<u8>>,
    /// How the text is laid out. Makebook takes it from the code page
    /// chosen when opening the text ([`Writing::from_code_page`]);
    /// [`Writing::detect`] chooses it from the text.
    pub writing: Writing,
    /// What we add to Makebook's typesetting; the defaults leave it out.
    pub typesetting: Typesetting,
    /// Language of the reader's scroll bar (field +0x10): see
    /// [`crate::gb::SCROLL_LANGUAGES`].
    pub scroll_language: u8,
    /// Bytes written after the volume table's −1. Makebook 4.92b reuses
    /// the table's buffer from one book to the next in a session, so its
    /// books can carry entries left over from earlier books there; the
    /// engine never reads them. Only for reproducing such books in tests.
    #[doc(hidden)]
    pub volume_table_tail: Vec<u8>,
    /// The same for the `~c` line table (+0x48).
    #[doc(hidden)]
    pub heading_table_tail: Vec<u8>,
    /// Keep compressed blocks the reader can't decode, as Makebook does,
    /// instead of storing them uncompressed. Only for reproducing such
    /// books in tests.
    #[doc(hidden)]
    pub keep_unreadable_blocks: bool,
    /// Pictures shown in turn when the book starts, before its cover, each
    /// at most 240×160. This project's reader only.
    pub splashes: Vec<Splash>,
}

/// A splash screen.
#[derive(Clone, Debug)]
pub struct Splash {
    pub image: crate::image::Image,
    /// How long to show it, in frames (60 a second); 0 waits for a button.
    pub frames: u16,
}

/// Whether a template is this project's reader rather than Makebook's.
pub fn is_our_reader(template: &[u8]) -> bool {
    our_reader_version(template) > 0
}

/// This project's reader's version (the marker's last digit), or 0 for
/// another template.
fn our_reader_version(template: &[u8]) -> u8 {
    use makebook_reader_core::book::{MARKER_AT, MARKER_NAME, TEMPLATE_END};
    let at = MARKER_AT + MARKER_NAME.len();
    if template.len() == TEMPLATE_END && template[MARKER_AT..at] == *MARKER_NAME {
        template[at].wrapping_sub(b'0').max(1)
    } else {
        0
    }
}

impl Default for Options {
    fn default() -> Self {
        Options {
            cart_title: String::new(),
            title: String::new(),
            author: "by Author".into(),
            user_name: String::new(),
            indent: 13,
            newlines_per_paragraph: 2,
            pad_to_power_of_two: true,
            compress_text: true,
            base_dir: PathBuf::from("."),
            midi: midi::Conversion::Makebook,
            instruments: None,
            scroll_language: 0,
            writing: Writing::Western,
            typesetting: Typesetting::default(),
            volume_table_tail: Vec::new(),
            heading_table_tail: Vec::new(),
            keep_unreadable_blocks: false,
            splashes: Vec::new(),
        }
    }
}

/// One element of a paragraph after markup parsing.
#[derive(Clone, Debug, PartialEq)]
enum Item {
    Char(char),
    Space,
    LinkStart(String),
    /// `~p{song}`: a link that plays a song; ended like a link.
    PlayStart(String),
    LinkEnd,
    /// `~ms{song}`, `~mc{song}`, `~mt{song}` (`~mt{}` stops the music).
    Music(MusicSlot, String),
    /// `~t{name}`.
    Target(String),
    Volume,
    Index,
    NoIndent,
    Picture(String),
    /// A marker inside a paragraph: ends the line as a paragraph end
    /// would, if it has text, and the rest of the paragraph starts a new,
    /// unindented line (which is kept even if empty).
    Break,
}

/// Where a song set with `~m` plays.
#[derive(Clone, Copy, Debug, PartialEq)]
enum MusicSlot {
    Splash,
    Cover,
    /// From the current line on.
    Text,
}

/// What a `~v` after the start of a paragraph becomes: not a volume but a
/// character drawn with the space's bitmap, numbered like other non-ASCII
/// glyphs. (Makebook 4.92b does this; which code point it uses internally
/// is unknown and doesn't matter.)
const STRAY_VOLUME: char = '\u{F8FF}';

/// The font character a layout character is drawn with.
fn drawn_as(c: char) -> char {
    if c == STRAY_VOLUME { ' ' } else { c }
}

struct Paragraph {
    items: Vec<Item>,
    /// Blank lines after the paragraph (newlines beyond two).
    blank_after: usize,
    /// Ended by newlines rather than by the end of the file.
    terminated: bool,
}

/// Split source text into paragraphs and parse markup.
/// The markup tag at `chars[i]` (a `~`), and where it ends.
/// Where the markup code at `i` ends, if there is one.
pub(crate) fn tag_end(chars: &[char], i: usize) -> Option<usize> {
    tag_at(chars, i).map(|(_, end)| end)
}

fn tag_at(chars: &[char], i: usize) -> Option<(Item, usize)> {
    let braced = |i: usize| -> Option<(String, usize)> {
        if chars.get(i) != Some(&'{') {
            return None;
        }
        let end = chars[i + 1..].iter().position(|&c| c == '}')? + i + 1;
        Some((chars[i + 1..end].iter().collect::<String>().trim().to_owned(), end + 1))
    };
    let next = chars.get(i + 1).copied();
    match next.map(|c| c.to_ascii_lowercase()) {
        Some('v') => Some((Item::Volume, i + 2)),
        Some('i') => Some((Item::Index, i + 2)),
        Some('c') => Some((Item::NoIndent, i + 2)),
        Some('t') => braced(i + 2).map(|(n, e)| (Item::Target(n), e)),
        Some('g') => braced(i + 2).map(|(n, e)| (Item::LinkStart(n), e)),
        Some('b') => braced(i + 2).map(|(n, e)| (Item::Picture(n), e)),
        Some('p') => braced(i + 2).map(|(n, e)| (Item::PlayStart(n), e)),
        Some('m') => {
            let slot = match chars.get(i + 2).map(|c| c.to_ascii_lowercase()) {
                Some('s') => Some(MusicSlot::Splash),
                Some('c') => Some(MusicSlot::Cover),
                Some('t') => Some(MusicSlot::Text),
                _ => None,
            };
            slot.and_then(|slot| braced(i + 3).map(|(n, e)| (Item::Music(slot, n), e)))
        }
        Some('/') if chars.get(i + 2).is_some_and(|c| c.eq_ignore_ascii_case(&'g') || c.eq_ignore_ascii_case(&'p')) => {
            Some((Item::LinkEnd, i + 3))
        }
        _ => None,
    }
}

fn parse(text: &str, newlines_per_paragraph: usize) -> Vec<Paragraph> {
    let text = text.replace("\r\n", "\n");
    let npp = newlines_per_paragraph.max(1);
    let chars: Vec<char> = text.chars().collect();
    let mut paras = Vec::new();
    let mut items = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            let run = chars[i..].iter().take_while(|&&c| c == '\n').count();
            i += run;
            if run < npp {
                if items.last() != Some(&Item::Space) {
                    items.push(Item::Space);
                }
            } else {
                paras.push(Paragraph { items: std::mem::take(&mut items), blank_after: run - npp, terminated: true });
            }
            continue;
        }
        if c == '~' {
            let tag = tag_at(&chars, i);
            if let Some((item, end)) = tag {
                // `~v`, `~i` and `~c` are markers at the start of a
                // paragraph. Inside one they end the line first, except
                // that in the middle of a source line `~v` is only a blank
                // character.
                let marker = matches!(item, Item::Volume | Item::Index | Item::NoIndent);
                if marker && !items.is_empty() {
                    let line_start = i > 0 && chars[i - 1] == '\n';
                    if item == Item::Volume && !line_start {
                        items.push(Item::Char(STRAY_VOLUME));
                    } else {
                        items.push(Item::Break);
                        items.push(item);
                    }
                } else {
                    items.push(item);
                }
                i = end;
                continue;
            }
        }
        // Runs of spaces count as one.
        if c != ' ' {
            items.push(Item::Char(c));
        } else if items.last() != Some(&Item::Space) {
            items.push(Item::Space);
        }
        i += 1;
    }
    if !items.is_empty() {
        paras.push(Paragraph { items, blank_after: 0, terminated: false });
    }
    paras
}

/// Split text into runs of paragraphs of one writing, each paragraph's
/// chosen from its letters (markup left out); paragraphs with no letters
/// take `main`. A run keeps the newlines that end its last paragraph.
fn writing_runs(text: &str, newlines_per_paragraph: usize, main: Writing) -> Vec<(String, Writing)> {
    let text = text.replace("\r\n", "\n");
    let chars: Vec<char> = text.chars().collect();
    let npp = newlines_per_paragraph.max(1);
    let mut runs: Vec<(String, Writing)> = Vec::new();
    let (mut start, mut i) = (0, 0);
    let mut letters = String::new();
    while i <= chars.len() {
        let end_of_paragraph = if i == chars.len() {
            Some(i)
        } else if chars[i] == '\n' {
            let run = chars[i..].iter().take_while(|&&c| c == '\n').count();
            if run >= npp { Some(i + run) } else { None }
        } else {
            None
        };
        if let Some(end) = end_of_paragraph {
            if end > start {
                let writing = Writing::detect_letters(&letters).unwrap_or(main);
                let para: String = chars[start..end].iter().collect();
                match runs.last_mut() {
                    Some((t, w)) if *w == writing => t.push_str(&para),
                    _ => runs.push((para, writing)),
                }
            }
            letters.clear();
            start = end;
            i = end.max(i + 1);
            continue;
        }
        if chars[i] == '~' {
            if let Some(end) = tag_end(&chars, i) {
                i = end;
                continue;
            }
        }
        letters.push(chars[i]);
        i += 1;
    }
    if runs.is_empty() {
        runs.push((String::new(), main));
    }
    runs
}

/// Makebook loads a GBA book's pictures as it reads the text, and reads a
/// `~b{...}` it can't load as a newline (its loader, at 0x418d00, returns
/// the newline code when it fails). Do the same, with a warning.
fn unreadable_pictures_to_newlines(text: &str, base_dir: &std::path::Path, warnings: &mut Vec<String>) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '~' {
            if let Some((item, end)) = tag_at(&chars, i) {
                if let Item::Picture(name) = &item {
                    if let Err(e) = load_picture(&base_dir.join(name)) {
                        let w = format!("{e}; Makebook reads it as a newline");
                        if !warnings.contains(&w) {
                            warnings.push(w);
                        }
                        out.push('\n');
                        i = end;
                        continue;
                    }
                }
                out.extend(&chars[i..end]);
                i = end;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// A picture prepared for the book.
struct Picture {
    width: u32,
    height: u32,
    record: Vec<u8>,
}

fn load_picture(path: &std::path::Path) -> Result<Picture, Error> {
    let data = std::fs::read(path).map_err(|e| Error::Format(format!("can't read picture {}: {e}", path.display())))?;
    if data.starts_with(&[0xFF, 0xD8]) {
        let (width, height) = jpeg_size(&data)
            .ok_or_else(|| Error::Format(format!("can't find the size of JPEG {}", path.display())))?;
        let mut record = vec![2, width as u8, height as u8];
        record.extend_from_slice(&data);
        Ok(Picture { width, height, record })
    } else if data.starts_with(b"BM") {
        let (width, height, rgb) = crate::image::decode_bmp(&data)
            .ok_or_else(|| Error::Unsupported(format!("BMP format of {}", path.display())))?;
        if width > 255 || height > 255 {
            return Err(Error::Format(format!("picture {} is larger than 255×255", path.display())));
        }
        let mut record = vec![1, width as u8, height as u8];
        for (r, g, b) in rgb {
            // BGR555, truncating each channel to 5 bits.
            let px = u16::from(b >> 3) << 10 | u16::from(g >> 3) << 5 | u16::from(r >> 3);
            record.extend(px.to_le_bytes());
        }
        Ok(Picture { width, height, record })
    } else {
        Err(Error::Unsupported(format!("picture format of {} (JPEG and BMP only)", path.display())))
    }
}

fn jpeg_size(d: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    while i + 9 < d.len() {
        if d[i] != 0xFF {
            return None;
        }
        let marker = d[i + 1];
        let len = usize::from(u16::from_be_bytes([d[i + 2], d[i + 3]]));
        if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
            let h = u32::from(u16::from_be_bytes([d[i + 5], d[i + 6]]));
            let w = u32::from(u16::from_be_bytes([d[i + 7], d[i + 8]]));
            return Some((w, h));
        }
        i += 2 + len;
    }
    None
}

/// Assigns glyph numbers in order of first appearance: `80 nn` for the
/// first 256, as Makebook's readers take them; this project's readers also
/// take `8p nn`, glyph 256 × p + nn, up to [`GLYPHS_OURS`].
pub(crate) struct Glyphs {
    /// The characters by number; a picture tile shows as U+FFFC.
    pub extra: Vec<char>,
    index: HashMap<char, u16>,
    /// GB picture tiles by glyph number: 16 pixels wide, two bytes a row.
    pub tiles: HashMap<u16, [u8; 32]>,
    /// Glyphs drawn here, not taken from a font (the GB scroll bar's icons).
    pub drawn: HashMap<u16, crate::font::Glyph>,
    /// How many the reader takes: 256, or [`GLYPHS_OURS`].
    pub limit: usize,
}

impl Default for Glyphs {
    fn default() -> Self {
        Glyphs { extra: Vec::new(), index: HashMap::new(), tiles: HashMap::new(), drawn: HashMap::new(), limit: 256 }
    }
}

/// Glyphs beyond ASCII that this project's readers take (codes `80 nn` to
/// `8F nn`).
pub const GLYPHS_OURS: usize = 4096;

/// The code for glyph `n` beyond ASCII.
fn glyph_code(n: u16) -> [u8; 2] {
    [0x80 | (n >> 8) as u8, n as u8]
}

impl Glyphs {
    /// Number a picture tile. Tiles are never shared, even blank ones.
    pub fn tile(&mut self, bits: [u8; 32], out: &mut Vec<u8>) -> Result<(), Error> {
        let n = self.next()?;
        self.extra.push(TILE);
        self.tiles.insert(n, bits);
        out.extend(glyph_code(n));
        Ok(())
    }

    /// Number a glyph of its own (never shared).
    pub fn drawn(&mut self, g: crate::font::Glyph, out: &mut Vec<u8>) -> Result<(), Error> {
        let n = self.next()?;
        self.extra.push(TILE);
        self.drawn.insert(n, g);
        out.extend(glyph_code(n));
        Ok(())
    }

    fn next(&self) -> Result<u16, Error> {
        if self.extra.len() < self.limit {
            return Ok(self.extra.len() as u16);
        }
        let ours = if self.limit < GLYPHS_OURS { "; this project's readers take 4,096" } else { "" };
        Err(Error::Unsupported(format!("more than {} glyphs beyond ASCII (counting GB picture tiles){ours}", self.limit)))
    }

    pub fn encode(&mut self, c: char, out: &mut Vec<u8>) -> Result<(), Error> {
        if (' '..='\u{7F}').contains(&c) {
            out.push(c as u8);
            return Ok(());
        }
        let n = match self.index.get(&c) {
            Some(&n) => n,
            None => {
                let n = self.next()?;
                self.extra.push(c);
                self.index.insert(c, n);
                n
            }
        };
        out.extend(glyph_code(n));
        Ok(())
    }
}

/// How a picture tile shows in [`Glyphs::extra`].
pub(crate) const TILE: char = '\u{FFFC}';

/// A picture for this project's GB reader, or a part of a tall one: the
/// screen columns it covers, each `height` bytes (top row first, a 1 bit
/// ink), the picture already placed in them.
pub(crate) struct GbPicture {
    pub first_column: u8,
    pub columns: u8,
    pub height: u16,
    pub data: Vec<u8>,
}

/// Most GB pictures (and parts) a book takes: one bank of 8-byte entries.
pub(crate) const GB_PICTURES_MAX: usize = 0x4000 / 8;

/// A picture for the GB reader as ink (true) or paper, row by row, at most
/// 160 pixels wide: a 1-bit BMP as Makebook takes it (a 1 bit is ink,
/// whatever its palette); anything else lightened to greys, made 160 wide if
/// wider, and dithered (Floyd–Steinberg). Also whether it was made smaller.
fn gb_ink(d: &[u8]) -> Result<(usize, usize, Vec<bool>, bool), Error> {
    let u32_at = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    if d.starts_with(b"BM") && d.get(28..30) == Some(&[1, 0]) && u32_at(30) == Some(0) {
        let bad = || Error::Format("the BMP is cut short".into());
        let data_at = u32_at(10).ok_or_else(bad)? as usize;
        let width = u32_at(18).ok_or_else(bad)? as i32;
        let height = u32_at(22).ok_or_else(bad)? as i32;
        if (1..=160).contains(&width) && height != 0 {
            let (w, h) = (width as usize, height.unsigned_abs() as usize);
            let row_len = w.div_ceil(32) * 4;
            let mut ink = Vec::with_capacity(w * h);
            for y in 0..h {
                let src = if height > 0 { h - 1 - y } else { y };
                let row = d.get(data_at + src * row_len..data_at + (src + 1) * row_len).ok_or_else(bad)?;
                ink.extend((0..w).map(|x| row[x / 8] & (0x80 >> (x % 8)) != 0));
            }
            return Ok((w, h, ink, false));
        }
    }
    let img = crate::image::Image::decode(d)?;
    let (w, h) = (img.width as usize, img.height as usize);
    if w == 0 || h == 0 {
        return Err(Error::Format("the picture is empty".into()));
    }
    let light: Vec<f32> = img.rgb.iter().map(|&(r, g, b)| 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b)).collect();
    // Wider than the screen: averaged down to 160 wide.
    let (nw, nh, mut light) = if w > 160 {
        let nh = ((h * 160 + w / 2) / w).max(1);
        let mut out = vec![0f32; 160 * nh];
        for ty in 0..nh {
            let (y0, y1) = (ty * h / nh, ((ty + 1) * h / nh).max(ty * h / nh + 1));
            for tx in 0..160 {
                let (x0, x1) = (tx * w / 160, ((tx + 1) * w / 160).max(tx * w / 160 + 1));
                let sum: f32 = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y, x))).map(|(y, x)| light[y * w + x]).sum();
                out[ty * 160 + tx] = sum / ((y1 - y0) * (x1 - x0)) as f32;
            }
        }
        (160, nh, out)
    } else {
        (w, h, light)
    };
    let mut ink = vec![false; nw * nh];
    for y in 0..nh {
        for x in 0..nw {
            let v = light[y * nw + x].clamp(0.0, 255.0);
            let dark = v < 128.0;
            ink[y * nw + x] = dark;
            let err = v - if dark { 0.0 } else { 255.0 };
            let mut spread = |dx: isize, dy: usize, k: f32| {
                let nx = x as isize + dx;
                if (0..nw as isize).contains(&nx) && y + dy < nh {
                    light[(y + dy) * nw + nx as usize] += err * k;
                }
            };
            spread(1, 0, 7.0 / 16.0);
            spread(-1, 1, 3.0 / 16.0);
            spread(0, 1, 5.0 / 16.0);
            spread(1, 1, 1.0 / 16.0);
        }
    }
    Ok((nw, nh, ink, w > 160))
}

/// A marker that starts a GB sector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Marker {
    Volume,
    Chapter,
}

/// Lays paragraphs out into engine lines.
pub(crate) struct Layout<'a> {
    screen: Screen,
    /// Right-to-left lines, Arabic letters joined, or CJK line breaking.
    writing: Writing,
    /// Laying out for a GB reader (no songs).
    gb: bool,
    /// This project's GB reader's version, or 0 for Makebook's: links from
    /// 2, pictures of its own from 3.
    gb_reader: u8,
    /// `~v` and `~c` in text order, with the line they apply to.
    pub markers: Vec<(u32, Marker)>,
    font: &'a Font,
    /// Italic and bold fonts, if any.
    typesetting: &'a Typesetting,
    indent: u8,
    pub glyphs: Glyphs,
    pub lines: Vec<Vec<u8>>,
    /// Link start code to repeat at the start of a continuation line.
    open_link: Option<Vec<u8>>,
    link_ids: HashMap<String, u32>,
    pub(crate) link_names: Vec<String>,
    pub(crate) targets: HashMap<String, u32>,
    /// Line of every `~c` in text order (+0x48).
    headings: Vec<u32>,
    volumes: Vec<u32>,
    pub(crate) index_line: Option<u32>,
    pictures: Vec<(String, Picture)>,
    /// Pictures for this project's GB reader (parts of tall ones apart).
    pub(crate) gb_pictures: Vec<GbPicture>,
    /// The lines each GB picture was laid out as, by name as written, for
    /// using it again.
    gb_picture_lines: HashMap<String, Vec<Vec<u8>>>,
    /// Songs in order of first use, by name as written.
    songs: Vec<(String, Song)>,
    /// +0x90 records: splash and cover songs, then `(line, song or −1)`.
    splash_song: Option<u32>,
    cover_song: Option<u32>,
    text_music: Vec<(u32, u32)>,
    pub warnings: Vec<String>,
    base_dir: PathBuf,
    midi: midi::Conversion,
}

/// A word: zero-width codes and characters up to the next space.
#[derive(Default)]
struct Word {
    items: Vec<Item>,
    width: u32,
}

impl Layout<'_> {
    /// Warn of characters no font has a glyph for (they show as blanks).
    fn warn_missing_glyphs(&mut self) {
        // (The fonts outlive the layout: copy the references, not `self`.)
        let fonts = Fonts::new(self.font, self.typesetting);
        let mut missing: Vec<char> = Vec::new();
        for &c in &self.glyphs.extra {
            let (c, _) = style::plain(drawn_as(c));
            if c != TILE && fonts.base_glyph(c).is_none() && !missing.contains(&c) {
                missing.push(c);
            }
        }
        if !missing.is_empty() {
            let list: Vec<String> = missing.iter().take(20).map(|c| format!("{:?} (U+{:04X})", c, u32::from(*c))).collect();
            let more = if missing.len() > 20 { format!(" and {} more", missing.len() - 20) } else { String::new() };
            self.warnings.push(format!("no font has {}{more}; they show as blanks (see --fallback-font)", list.join(", ")));
        }
        let mut cut: Vec<char> = Vec::new();
        for &c in &self.glyphs.extra {
            let (c, _) = style::plain(drawn_as(c));
            if c != TILE && fonts.cut_off(c) && !cut.contains(&c) {
                cut.push(c);
            }
        }
        if !cut.is_empty() {
            let list: String = cut.iter().take(40).collect();
            let more = if cut.len() > 40 { format!(" and {} more", cut.len() - 40) } else { String::new() };
            self.warnings.push(format!(
                "{} characters from fallback fonts don't fit the book's {}-pixel lines and lose pixels: {list}{more}",
                cut.len(),
                self.font.height
            ));
        }
    }

    fn fonts(&self) -> Fonts<'_> {
        Fonts::new(self.font, self.typesetting)
    }

    fn width(&self, c: char) -> u32 {
        // Makebook's word reader counts a combining glyph (such as a Hebrew
        // vowel point) as no width.
        let g: Glyph = self.fonts().glyph(drawn_as(c));
        if g.combining { 0 } else { u32::from(g.width) }
    }

    fn link_id(&mut self, name: &str) -> u32 {
        if let Some(&id) = self.link_ids.get(name) {
            return id;
        }
        let id = self.link_names.len() as u32;
        self.link_names.push(name.to_owned());
        self.link_ids.insert(name.to_owned(), id);
        id
    }

    /// The number of a song, converting it on first use. A song that can't
    /// be read or converted is reported and its markup ignored, as Makebook
    /// does ("Error in file …").
    fn song_id(&mut self, name: &str) -> Option<u32> {
        if let Some(i) = self.songs.iter().position(|(n, _)| n == name) {
            return Some(i as u32);
        }
        let path = self.base_dir.join(name);
        let song = std::fs::read(&path).map_err(Error::from).and_then(|d| midi::convert_with(&d, self.midi));
        match song {
            Ok(song) => {
                self.songs.push((name.to_owned(), song));
                Some(self.songs.len() as u32 - 1)
            }
            Err(e) => {
                let w = format!("song {name:?} left out: {e}");
                if !self.warnings.contains(&w) {
                    self.warnings.push(w);
                }
                None
            }
        }
    }

    fn current_line(&self) -> u32 {
        self.lines.len().saturating_sub(1) as u32
    }

    /// Emit a zero-width item into `line`, recording markers at `line_no`.
    fn emit_code(&mut self, item: &Item, line: &mut Vec<u8>, line_no: u32) {
        match item {
            Item::LinkStart(name) => {
                let id = self.link_id(name);
                let mut code = vec![0x04, 0x01];
                code.extend(id.to_be_bytes());
                line.extend(&code);
                self.open_link = Some(code);
            }
            Item::PlayStart(name) => {
                if let Some(id) = self.song_id(name) {
                    let mut code = vec![0x04, 0x02];
                    code.extend(id.to_be_bytes());
                    line.extend(&code);
                    self.open_link = Some(code);
                }
            }
            Item::Music(slot, name) => {
                let song = if name.is_empty() && *slot == MusicSlot::Text { Some(u32::MAX) } else { self.song_id(name) };
                if let Some(song) = song {
                    match slot {
                        MusicSlot::Splash => self.splash_song = Some(song),
                        MusicSlot::Cover => self.cover_song = Some(song),
                        MusicSlot::Text => self.text_music.push((line_no, song)),
                    }
                }
            }
            Item::LinkEnd => {
                line.extend([0x04, 0x00]);
                self.open_link = None;
            }
            Item::Target(name) => {
                self.targets.entry(name.clone()).or_insert(line_no);
            }
            Item::NoIndent => {
                self.headings.push(line_no);
                self.markers.push((line_no, Marker::Chapter));
            }
            Item::Volume => {
                self.volumes.push(line_no);
                self.markers.push((line_no, Marker::Volume));
            }
            Item::Index => {
                self.index_line.get_or_insert(line_no);
            }
            _ => {}
        }
    }

    fn paragraph(&mut self, para: &Paragraph) -> Result<(), Error> {
        // Split into segments at pictures; each segment is wrapped text.
        // A picture ends the line before it only if that line has content;
        // spaces alone make no line. After a picture or a break, a paragraph
        // that ends in newlines still ends its (possibly empty) last line,
        // but one ended by the end of the file doesn't.
        let has_content = |seg: &[Item]| seg.iter().any(|i| !matches!(i, Item::Space));
        let mut segment: Vec<Item> = Vec::new();
        let mut first = true;
        // On GB, the text after a picture is indented like a paragraph's.
        let mut indent_next = false;
        for item in &para.items {
            if let Item::Picture(path) = item {
                if has_content(&segment) {
                    self.text(&segment, first || indent_next, false)?;
                }
                segment.clear();
                let unusable = if self.gb { self.gb_picture(path)? } else { None };
                if let Some(why) = unusable {
                    // A GB book takes only 1-bit BMPs. In place of any other
                    // picture (a JPEG of any size, or a file it can't open),
                    // Makebook 4.92b shows a message and puts two empty,
                    // indented lines, and indents the text after it.
                    for _ in 0..2 {
                        let blank = self.blank_line(true);
                        self.lines.push(blank);
                    }
                    indent_next = true;
                    let w = format!("{why}; left out as blank lines");
                    if !self.warnings.contains(&w) {
                        self.warnings.push(w);
                    }
                } else if !self.gb {
                    self.picture(path)?;
                }
                first = false;
            } else if let Item::Break = item {
                // A line without text isn't ended; its codes carry over.
                if segment.iter().any(|i| matches!(i, Item::Char(_))) {
                    self.text(&std::mem::take(&mut segment), first || indent_next, true)?;
                    first = false;
                    indent_next = false;
                } else {
                    segment.retain(|i| !matches!(i, Item::Space));
                }
            } else {
                segment.push(item.clone());
            }
        }
        if has_content(&segment) || (!first && para.terminated) {
            if indent_next && !has_content(&segment) {
                let blank = self.blank_line(true);
                self.lines.push(blank);
            } else {
                self.text(&segment, first || indent_next, true)?;
            }
        }
        for _ in 0..para.blank_after {
            let blank = self.blank_line(true);
            self.lines.push(blank);
        }
        Ok(())
    }

    /// Lay out a GB picture: on this project's reader from version 3 as a
    /// picture of its own, else as Makebook does. Returns why, if the
    /// picture can't be used.
    fn gb_picture(&mut self, path: &str) -> Result<Option<String>, Error> {
        if self.gb_reader >= 3 { self.gb_picture_ours(path) } else { self.gb_picture_makebook(path) }
    }

    /// Lay out a picture for this project's GB reader: centred, in ink and
    /// paper (see [`gb_ink`]), a line of the text for each line height of
    /// it, `03` and its number (u16 LE) and which line of it. A picture
    /// taller than a bank's worth is kept in parts, each numbered.
    fn gb_picture_ours(&mut self, path: &str) -> Result<Option<String>, Error> {
        if let Some(lines) = self.gb_picture_lines.get(path) {
            self.lines.extend(lines.iter().cloned());
            return Ok(None);
        }
        let full = self.base_dir.join(path);
        let d = match std::fs::read(&full) {
            Ok(d) => d,
            Err(e) => return Ok(Some(format!("can't read picture {}: {e}", full.display()))),
        };
        let (w, h, ink, smaller) = match gb_ink(&d) {
            Ok(v) => v,
            Err(e) => return Ok(Some(format!("{}: {e}", full.display()))),
        };
        if smaller {
            self.warnings.push(format!("{} is wider than the screen; made 160 pixels wide", full.display()));
        }
        let line_height = (usize::from(self.font.height) + usize::from(self.font.reserved[0])).max(1);
        let x0 = (self.screen.width as usize - w) / 2;
        let first = x0 / 8;
        let columns = (x0 + w - 1) / 8 - first + 1;
        let strips = h.div_ceil(line_height);
        let per_part = (0x4000 / (columns * line_height)).clamp(1, 255);
        let mut lines = Vec::new();
        for start in (0..strips).step_by(per_part) {
            let count = per_part.min(strips - start);
            let (y0, y1) = (start * line_height, ((start + count) * line_height).min(h));
            let mut data = Vec::with_capacity(columns * (y1 - y0));
            for c in first..first + columns {
                for y in y0..y1 {
                    let mut b = 0u8;
                    for bit in 0..8 {
                        let x = c * 8 + bit;
                        if (x0..x0 + w).contains(&x) && ink[y * w + x - x0] {
                            b |= 0x80 >> bit;
                        }
                    }
                    data.push(b);
                }
            }
            let n = self.gb_pictures.len();
            if n >= GB_PICTURES_MAX {
                return Err(Error::Format(format!("more than {GB_PICTURES_MAX} pictures (counting each 16 KB of a tall one)")));
            }
            self.gb_pictures.push(GbPicture { first_column: first as u8, columns: columns as u8, height: (y1 - y0) as u16, data });
            for s in 0..count {
                lines.push(vec![0x03, n as u8, (n >> 8) as u8, s as u8]);
            }
        }
        self.lines.extend(lines.iter().cloned());
        self.gb_picture_lines.insert(path.to_owned(), lines);
        Ok(None)
    }

    /// Lay out a GB picture as Makebook does, as glyphs: the 1-bit BMP is
    /// cut into tiles 16 pixels wide and a line high, each a glyph of its
    /// own, with the bits copied as they are (palette ignored, so a 1 bit is
    /// drawn dark). One line of tiles per text line, starting `01 x`.
    fn gb_picture_makebook(&mut self, path: &str) -> Result<Option<String>, Error> {
        let full = self.base_dir.join(path);
        let d = match std::fs::read(&full) {
            Ok(d) => d,
            Err(e) => return Ok(Some(format!("can't read picture {}: {e}", full.display()))),
        };
        if !d.starts_with(b"BM") {
            return Ok(Some(format!("{}: a GB book takes only 1-bit BMPs, not JPEGs", full.display())));
        }
        if d.len() > 0x1000 {
            self.warnings.push(format!(
                "{} is over 4 KB; Makebook reads only the first 4 KB of a GB picture, so its books would differ",
                full.display()
            ));
        }
        // Makebook's checks (its loader at 0x418dd0): a 40-byte header, 1 bit
        // a pixel, 160 pixels wide, and a whole number of lines high.
        let unusable = |why: &str| Ok(Some(format!("{}: {why}", full.display())));
        let bad = || Error::Format(format!("{}: the BMP is cut short", full.display()));
        let u32_at = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
        let data_at = u32_at(10).ok_or_else(bad)? as usize;
        let width = u32_at(18).ok_or_else(bad)? as i32;
        let height = u32_at(22).ok_or_else(bad)? as i32;
        let line_height = usize::from(self.font.height) + usize::from(self.font.reserved[0]);
        if d.get(14..16) != Some(&[40, 0]) || u32_at(30) != Some(0) {
            return unusable("not a BMP Makebook can read (it needs the usual 40-byte header, uncompressed)");
        }
        if d.get(28..30) != Some(&[1, 0]) {
            return unusable("a GB book takes only 1-bit BMPs");
        }
        if width != 160 {
            return unusable("the BMP is not 160 pixels wide");
        }
        if height == 0 || height.unsigned_abs() as usize % line_height != 0 {
            return unusable(&format!("the BMP's height is not a multiple of the line height ({line_height})"));
        }
        let (w, h) = (width as usize, height.unsigned_abs() as usize);
        let row_len = w.div_ceil(32) * 4;
        // Pixel row y, top first, as 16-bit tile columns (bits past the
        // width cleared).
        let row = |y: usize| -> Option<Vec<u8>> {
            let src = if height > 0 { h - 1 - y } else { y };
            let mut r = d.get(data_at + src * row_len..data_at + (src + 1) * row_len)?.to_vec();
            r.resize(w.div_ceil(16) * 2, 0);
            for x in w..r.len() * 8 {
                r[x / 8] &= !(0x80 >> (x % 8));
            }
            Some(r)
        };
        let tiles_across = w.div_ceil(16);
        let x = ((self.screen.width as usize - tiles_across * 16) / 2) as u8;
        for strip in 0..h.div_ceil(line_height) {
            let rows: Vec<Vec<u8>> = (strip * line_height..((strip + 1) * line_height).min(h))
                .map(row)
                .collect::<Option<_>>()
                .ok_or_else(bad)?;
            let mut line = vec![0x01, x];
            for t in 0..tiles_across {
                let mut bits = [0u8; 32];
                for (y, r) in rows.iter().enumerate().take(16) {
                    bits[2 * y..2 * y + 2].copy_from_slice(&r[2 * t..2 * t + 2]);
                }
                self.glyphs.tile(bits, &mut line)?;
            }
            self.lines.push(line);
        }
        Ok(None)
    }

    fn picture(&mut self, path: &str) -> Result<(), Error> {
        // A picture used again is stored once (by name as written).
        let known = self.pictures.iter().position(|(name, _)| name == path);
        let n = known.unwrap_or(self.pictures.len()) as u16;
        let new = match known {
            Some(_) => None,
            None => Some(load_picture(&self.base_dir.join(path))?),
        };
        let pic = new.as_ref().unwrap_or_else(|| &self.pictures[n as usize].1);
        let strips = pic.height.div_ceil(u32::from(self.font.height));
        let x = (self.screen.width.saturating_sub(pic.width) / 2) as u8;
        for s in 0..strips {
            let mut line = vec![0x01, x, 0x03];
            line.extend(n.to_le_bytes());
            line.push(s as u8);
            self.lines.push(line);
        }
        if let Some(pic) = new {
            self.pictures.push((path.to_owned(), pic));
        }
        Ok(())
    }

    /// Cut a word as Makebook 4.92b's word reader does (`GetWord`, at
    /// 0x4179fa): a character is taken while the width so far, counting it,
    /// plus its width again is under `screen.cut`; from `screen.hyphen_from`
    /// on, the character is taken and, if another follows, a hyphen too,
    /// whose width is counted in place of the next character's.
    /// `followed_by_space`: the reader's terminator is a space. The width of
    /// the terminator, or of the character that stopped the reader, is
    /// subtracted at the end.
    fn cut(&self, word: Word, followed_by_space: bool) -> Vec<Word> {
        let n_chars = word.items.iter().filter(|i| matches!(i, Item::Char(_))).count();
        if word.width + 2 * 16 < self.screen.cut || n_chars == 0 {
            return vec![word]; // well short of the limit (no glyph is wider than 16)
        }
        let char_width = |i: &Item| match i { Item::Char(c) => Some(self.width(*c)), _ => None };
        let end_width = if followed_by_space { self.width(' ') } else { 0 };
        let items = word.items;
        let next_char = |from: usize| items[from..].iter().position(|i| char_width(i).is_some()).map(|p| p + from);
        let mut pieces = Vec::new();
        let mut piece = Word::default();
        // `pending`: index of the character being considered.
        let mut pending = next_char(0);
        // Codes before the first character go with the first piece.
        let mut copied = 0;
        while let Some(start) = pending {
            piece.items.extend(items[copied..start].iter().cloned());
            copied = start;
            let mut s = char_width(&items[start]).unwrap();
            let mut cur = Some(start);
            while let Some(c) = cur {
                let w = char_width(&items[c]).unwrap();
                if s + w >= self.screen.cut {
                    break;
                }
                // Take the character and any codes up to the next one.
                let next = next_char(c + 1);
                let upto = next.unwrap_or(items.len());
                piece.items.extend(items[copied..upto].iter().cloned());
                copied = upto;
                let next_w = next.map_or(end_width, |n| char_width(&items[n]).unwrap());
                if s >= self.screen.hyphen_from {
                    // Here Makebook stores the character's low byte, sign
                    // extended (`movsx` in 4.92b; `(char) c` in 2.3b): ”
                    // (U+201D) turns into U+001D, and a character from
                    // U+0080 to U+00FF into U+FF80–U+FFFF.
                    let at = piece.items.len() - (upto - c);
                    if let Item::Char(ch) = piece.items[at] {
                        // (A styled character keeps its style.)
                        let (base, st) = style::plain(ch);
                        let low = u32::from(base) & 0xFF;
                        let stored = if low >= 0x80 { 0xFF00 | low } else { low };
                        if stored != u32::from(base) {
                            let stored = char::from_u32(stored).unwrap_or(base);
                            let stored = style::styled(stored, st).unwrap_or(stored);
                            piece.items[at] = Item::Char(stored);
                        }
                    }
                    // A hyphen follows if the word goes on, and its width is
                    // counted in place of the next character's (which is
                    // still taken off at the end, as in the other branch).
                    if next.is_some() {
                        piece.items.insert(piece.items.len() - (upto - c - 1), Item::Char('-'));
                        s += self.width('-');
                    }
                } else {
                    s += next_w;
                }
                cur = next;
            }
            let terminator = cur.map_or(end_width, |c| char_width(&items[c]).unwrap());
            piece.width = s.saturating_sub(terminator);
            pieces.push(std::mem::take(&mut piece));
            pending = cur;
        }
        if let Some(last) = pieces.last_mut() {
            last.items.extend(items[copied..].iter().cloned());
        }
        pieces
    }

    /// Lay out one run of text. `starts_paragraph`: indent rules apply;
    /// `ends_paragraph`: add the paragraph's closing space.
    fn text(&mut self, items: &[Item], starts_paragraph: bool, ends_paragraph: bool) -> Result<(), Error> {
        let no_indent = matches!(items.first(), Some(Item::Volume | Item::Index | Item::NoIndent));
        let indented = starts_paragraph && !no_indent && self.indent > 0;

        // Words with their trailing-space flags. Spaces before the first
        // character are dropped.
        let mut words: Vec<(Word, bool)> = Vec::new();
        let mut w = Word::default();
        let mut seen_char = false;
        for item in items {
            match item {
                Item::Space if !seen_char => {}
                Item::Space => {
                    words.push((std::mem::take(&mut w), true));
                }
                Item::Char(c) => {
                    seen_char = true;
                    w.width += self.width(*c);
                    w.items.push(item.clone());
                }
                _ => w.items.push(item.clone()),
            }
        }
        let trailing = std::mem::take(&mut w);
        if !trailing.items.is_empty() {
            words.push((trailing, false));
        }
        if ends_paragraph && seen_char {
            // The closing space goes after the last character, before any
            // trailing codes such as a link end (`[>] 04 00`).
            let (mut last, space) = words.pop().expect("seen_char implies a word");
            let has_chars = last.items.iter().any(|i| matches!(i, Item::Char(_)));
            if has_chars {
                let split = last.items.iter().rposition(|i| matches!(i, Item::Char(_))).unwrap() + 1;
                let codes = last.items.split_off(split);
                words.push((last, true));
                if !codes.is_empty() {
                    words.push((Word { items: codes, width: 0 }, false));
                }
            } else {
                // Only codes after a space: the space is already there.
                words.push((last, space));
            }
        }

        // Cut words that are too wide into pieces, each laid out as a word.
        let mut words: Vec<(Word, bool)> = words
            .into_iter()
            .flat_map(|(word, space_after)| {
                let pieces = self.cut(word, space_after);
                let n = pieces.len();
                pieces.into_iter().enumerate().map(move |(i, p)| (p, i + 1 < n || space_after))
            })
            .collect();
        if self.writing == Writing::Arabic {
            // Makebook shapes each piece after cutting and counts its width
            // again from the shaped glyphs.
            for (word, _) in &mut words {
                word.items = shape_items(&word.items);
                word.width = word.items.iter().map(|i| if let Item::Char(c) = i { self.width(*c) } else { 0 }).sum();
            }
        }
        if self.writing.right_to_left() {
            // Right to left, codes after a word's last character (such as a
            // link end) come after the space that follows it.
            for i in 0..words.len().saturating_sub(1) {
                if !words[i].1 {
                    continue;
                }
                let Some(last) = words[i].0.items.iter().rposition(|it| matches!(it, Item::Char(_))) else { continue };
                let codes = words[i].0.items.split_off(last + 1);
                if !codes.is_empty() {
                    let next = &mut words[i + 1].0.items;
                    next.splice(0..0, codes);
                }
            }
        }

        let space = self.width(' ');
        let mut line: Vec<Tok> = Vec::new();
        let mut x = if indented { u32::from(self.indent) } else { 0 };
        let mut first_line = true;
        let mut pending_space = false;
        self.lines.push(Vec::new()); // placeholder for the line being built
        for (word, space_after) in words {
            let has_chars = word.width > 0 || word.items.iter().any(|i| matches!(i, Item::Char(_)));
            let limit = self.screen.wrap + u32::from(first_line && indented);
            let extra = if pending_space { space } else { 0 };
            // Wrap if the word doesn't fit, unless the line is still empty
            // (x = 0). An indented line counts as started.
            if x > 0 && has_chars && x + extra + word.width > limit {
                let fits = pending_space && x + space <= limit + SPACE_SLACK;
                if fits {
                    line.push(Tok::Char(' '));
                    x += space;
                }
                let done = std::mem::take(&mut line);
                let encoded = self.finish_line(done, x, first_line && indented, pending_space && !fits)?;
                *self.lines.last_mut().unwrap() = encoded;
                self.lines.push(Vec::new());
                x = 0;
                first_line = false;
                if let Some(code) = &self.open_link {
                    line.push(Tok::Code(code.clone()));
                }
            } else if pending_space && (has_chars || x + space <= limit + SPACE_SLACK) {
                // A space before codes only (such as a link end) is kept
                // only if it fits.
                line.push(Tok::Char(' '));
                x += space;
            }
            let line_no = self.current_line();
            for item in &word.items {
                match item {
                    Item::Char(c) => line.push(Tok::Char(*c)),
                    other => {
                        let mut code = Vec::new();
                        self.emit_code(other, &mut code, line_no);
                        if !code.is_empty() {
                            line.push(Tok::Code(code));
                        }
                    }
                }
            }
            // Makebook's idea of the width, which leaves out a hyphen added
            // by `cut`.
            x += word.width;
            pending_space = space_after;
        }
        // A trailing space is kept only if it fits, like a word.
        let fits = pending_space && x + space <= self.screen.wrap + u32::from(first_line && indented) + SPACE_SLACK;
        if fits {
            line.push(Tok::Char(' '));
            x += space;
        }
        let encoded = self.finish_line(line, x, first_line && indented, pending_space && !fits)?;
        *self.lines.last_mut().unwrap() = encoded;
        Ok(())
    }

    /// Encode a finished line. Left to right: `01 indent` on an indented
    /// line, then the tokens. Right to left (Makebook's layout for code
    /// pages 1255 and 1256): the tokens reversed, after `01 x` with x the
    /// screen width less the line's width as Makebook counts it (from 1, or
    /// from the indent on an indented line: `x` here). When the line's
    /// closing space didn't fit, Makebook counts the line as full: x = 1.
    /// Glyphs are numbered in the order they are stored.
    fn finish_line(&mut self, mut toks: Vec<Tok>, x: u32, indented: bool, dropped_space: bool) -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        if self.writing.right_to_left() {
            let width = if indented { x } else { x + 1 };
            let pen = if dropped_space { 1 } else { self.screen.width.saturating_sub(width) };
            out.extend([0x01, pen.min(0xFF) as u8]);
            toks.reverse();
        } else if indented {
            out.extend([0x01, self.indent]);
        }
        for t in toks {
            match t {
                Tok::Char(c) => self.glyphs.encode(c, &mut out)?,
                Tok::Code(code) => out.extend(code),
            }
        }
        Ok(out)
    }

    /// An empty line: just the indent, when `indented`.
    fn blank_line(&self, indented: bool) -> Vec<u8> {
        match (self.writing.right_to_left(), indented) {
            (false, true) => vec![0x01, self.indent],
            (false, false) => Vec::new(),
            (true, true) => vec![0x01, (self.screen.width - u32::from(self.indent)) as u8],
            (true, false) => vec![0x01, (self.screen.width - 1) as u8],
        }
    }
}

/// A piece of a line being built: a character, or an engine code.
enum Tok {
    Char(char),
    Code(Vec<u8>),
}

/// Little-endian u32 writer for the configuration table.
/// Shape the Arabic letters of each run of characters (a word or piece of
/// one, or the part of it between codes).
fn shape_items(items: &[Item]) -> Vec<Item> {
    let mut out = Vec::with_capacity(items.len());
    let mut run = Vec::new();
    for item in items.iter().chain([&Item::Space]) {
        if let Item::Char(c) = item {
            run.push(*c);
            continue;
        }
        out.extend(crate::arabic::shape(&run).into_iter().map(Item::Char));
        run.clear();
        out.push(item.clone());
    }
    out.pop();
    out
}

fn put(rom: &mut [u8], field: usize, value: u32) {
    rom[TABLE + field..TABLE + field + 4].copy_from_slice(&value.to_le_bytes());
}

fn align4(v: &mut Vec<u8>, fill: u8) {
    while v.len() % 4 != 0 {
        v.push(fill);
    }
}

/// A length-prefixed string in a cleared 256-byte area.
fn pascal(rom: &mut [u8], at: usize, bytes: &[u8]) {
    rom[at..at + 256].fill(0);
    rom[at] = bytes.len() as u8;
    rom[at + 1..at + 1 + bytes.len()].copy_from_slice(bytes);
}

/// Typesetting beyond Makebook's, for GB and GBA books. The defaults are
/// Makebook's: none of it.
#[derive(Clone, Debug, Default)]
pub struct Typesetting {
    /// Fonts for characters the book's font leaves empty, tried in order.
    pub fallback_fonts: Vec<Font>,
    /// Italic glyphs, at the code points of the characters they draw.
    /// Characters it leaves empty are drawn slanted ([`crate::style`]).
    pub italic_font: Option<Font>,
    /// Bold glyphs, likewise. Characters it leaves empty are thickened.
    pub bold_font: Option<Font>,
    /// Read Markdown's emphasis (`*italic*`, `**bold**` and the like).
    pub markdown: bool,
    /// Choose the writing of each paragraph from its letters, so a book
    /// can mix scripts: an English book quoting a Hebrew paragraph, or a
    /// Japanese one with English notes. Paragraphs with no letters (such
    /// as headings of numbers) take [`Options::writing`].
    pub mixed_writing: bool,
}

/// The result of building: the ROM and the engine lines, for inspection.
pub struct Built {
    pub rom: Vec<u8>,
    pub lines: Vec<Vec<u8>>,
    /// Problems in the source that didn't stop the build, such as links to
    /// targets that don't exist.
    pub warnings: Vec<String>,
    /// The characters numbered `80 00`, `80 01`, … in the book.
    pub glyphs: Vec<char>,
    /// How many glyphs beyond ASCII the reader takes.
    pub glyph_limit: usize,
}

/// Lay source text out into engine lines. `reader`: this project's reader's
/// version, or 0 for Makebook's. `gb`: for a GB reader, which has no songs,
/// nor links unless `reader` is 2 or more; their markup is dropped.
#[allow(clippy::too_many_arguments)]
pub(crate) fn lay_out<'a>(
    font: &'a Font,
    source: &str,
    newlines_per_paragraph: usize,
    indent: u8,
    base_dir: &std::path::Path,
    screen: Screen,
    gb: bool,
    reader: u8,
    writing: Writing,
    typesetting: &'a Typesetting,
    midi: midi::Conversion,
) -> Result<Layout<'a>, Error> {
    let gb_reader = if gb { reader } else { 0 };
    let mut glyphs = Glyphs::default();
    if (gb && reader >= 4) || (!gb && reader >= 2) {
        glyphs.limit = GLYPHS_OURS;
    }
    let mut layout = Layout {
        screen,
        writing,
        gb,
        gb_reader,
        markers: Vec::new(),
        font,
        typesetting,
        indent,
        glyphs,
        lines: Vec::new(),
        open_link: None,
        link_ids: HashMap::new(),
        link_names: Vec::new(),
        targets: HashMap::new(),
        headings: Vec::new(),
        volumes: Vec::new(),
        index_line: None,
        pictures: Vec::new(),
        gb_pictures: Vec::new(),
        gb_picture_lines: HashMap::new(),
        songs: Vec::new(),
        splash_song: None,
        cover_song: None,
        text_music: Vec::new(),
        warnings: Vec::new(),
        base_dir: base_dir.to_owned(),
        midi,
    };
    let styled = style::apply(source, typesetting.markdown, &layout.fonts());
    let replaced;
    let source = if gb {
        styled.as_str()
    } else {
        replaced = unreadable_pictures_to_newlines(&styled, base_dir, &mut layout.warnings);
        replaced.as_str()
    };
    let runs = if typesetting.mixed_writing {
        writing_runs(source, newlines_per_paragraph, writing)
    } else {
        vec![(source.to_owned(), writing)]
    };
    let mut dropped = false;
    let count = runs.len();
    for (n, (text, writing)) in runs.into_iter().enumerate() {
        layout.writing = writing;
        if writing.cjk() {
            layout.cjk(&text, newlines_per_paragraph, n + 1 == count)?;
            continue;
        }
        for mut p in parse(&text, newlines_per_paragraph) {
            if gb {
                let before = p.items.len();
                p.items.retain(|i| match i {
                    Item::PlayStart(_) | Item::Music(..) => false,
                    Item::LinkStart(_) | Item::LinkEnd | Item::Target(_) => gb_reader >= 2,
                    _ => true,
                });
                dropped |= p.items.len() != before;
            }
            layout.paragraph(&p)?;
        }
    }
    let w = if gb_reader >= 2 { "songs are left out: the GB reader has no music" } else { "links and songs are left out: the GB reader has none" }.to_owned();
    if dropped && !layout.warnings.contains(&w) {
        layout.warnings.push(w);
    }
    layout.warn_missing_glyphs();
    Ok(layout)
}

/// Build a book ROM from source text.
pub fn build(template: &[u8], font: &Font, source: &str, opts: &Options) -> Result<Built, Error> {
    let ours = is_our_reader(template);
    if !ours && template.len() != TEMPLATE_LEN {
        return Err(Error::Unsupported(format!(
            "template is {} bytes; only the Makebook 4.92b book.gba ({TEMPLATE_LEN} bytes) and this project's reader are supported",
            template.len()
        )));
    }
    if !ours && !opts.splashes.is_empty() {
        return Err(Error::Unsupported("splash screens need this project's reader, not Makebook's template".into()));
    }
    for s in &opts.splashes {
        if s.image.width > 240 || s.image.height > 160 {
            return Err(Error::Format(format!(
                "a splash screen is {}×{}; the screen is 240×160",
                s.image.width, s.image.height
            )));
        }
    }
    let mut layout = lay_out(font, source, opts.newlines_per_paragraph, opts.indent, &opts.base_dir, GBA_SCREEN, false, our_reader_version(template), opts.writing, &opts.typesetting, opts.midi)?;
    if ours {
        // This project's reader doesn't decode JPEG: store the pixels.
        for (_, p) in &mut layout.pictures {
            if p.record.first() == Some(&2) {
                let image = crate::image::Image::decode(&p.record[3..])?;
                let mut record = vec![1, image.width as u8, image.height as u8];
                for px in image.bgr555() {
                    record.extend(px.to_le_bytes());
                }
                p.record = record;
            }
        }
    }
    let lines = layout.lines.clone();
    // The title and author are encoded like text (`80 nn` for characters
    // outside ASCII), numbering any new glyphs after the text's.
    let mut label = |s: &str| -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        for c in s.chars() {
            layout.glyphs.encode(c, &mut out)?;
        }
        if out.len() > 255 {
            return Err(Error::Format(format!("{s:?} is longer than 255 bytes")));
        }
        Ok(out)
    };
    let title_bytes = label(&opts.title)?;
    let author_bytes = label(&opts.author)?;

    // Blocks: greedy up to BLOCK_LIMIT decompressed bytes.
    let mut blocks: Vec<(usize, usize, Vec<u8>)> = Vec::new(); // (first, count, raw)
    let mut raw = Vec::new();
    let mut first = 0;
    for (n, l) in lines.iter().enumerate() {
        if !raw.is_empty() && raw.len() + 1 + l.len() > BLOCK_LIMIT {
            blocks.push((first, n - first, std::mem::take(&mut raw)));
            first = n;
        }
        raw.push(l.len() as u8);
        raw.extend(l);
    }
    if !raw.is_empty() || lines.is_empty() {
        blocks.push((first, lines.len() - first, raw));
    }

    let mut rom = template.to_vec();
    align4(&mut rom, 0);
    let addr = |rom: &Vec<u8>| ROM_BASE + rom.len() as u32;

    // Line lookup table: a block at or before line 16·i.
    { let a = addr(&rom); put(&mut rom, 0x3C, a); }
    let mut b = 0;
    for i in 0..lines.len().div_ceil(LOOKUP_STEP) {
        // Makebook stays on a block that ends exactly at line 16·i (the
        // engine walks forward from the block it is given).
        while blocks[b].0 + blocks[b].1 < i * LOOKUP_STEP {
            b += 1;
        }
        rom.extend((b as u32).to_le_bytes());
    }

    // Block records, then a sentinel record.
    // A block that compression doesn't shrink is stored as it is (flags 0).
    // (Which Makebook does on a tie is not known.)
    let compressed: Vec<(Vec<u8>, bool)> = blocks
        .iter()
        .map(|(_, _, raw)| {
            if !opts.compress_text {
                return (raw.clone(), false);
            }
            let packed = compress(raw);
            // The reader's tree builder can leave a symbol out of the tree
            // (see `compress::build_tree`); Makebook writes such blocks
            // anyway, and the reader garbles them. Store those as they are.
            let readable = opts.keep_unreadable_blocks || super::compress::decompress(&packed).is_ok_and(|d| d == *raw);
            if readable && packed.len() < raw.len() { (packed, true) } else { (raw.clone(), false) }
        })
        .collect();
    { let a = addr(&rom); put(&mut rom, 0x44, a); }
    let mut offset = 0u32;
    for ((first, count, _), (data, packed)) in blocks.iter().zip(&compressed) {
        rom.extend((*first as u32).to_le_bytes());
        rom.extend((*count as u16).to_le_bytes());
        rom.extend(offset.to_le_bytes());
        rom.extend((data.len() as u16).to_le_bytes());
        rom.push(u8::from(*packed));
        offset += data.len() as u32;
    }
    rom.extend([0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    align4(&mut rom, 0);

    // `~c` lines and volume starts.
    { let a = addr(&rom); put(&mut rom, 0x48, a); }
    let mut warnings = std::mem::take(&mut layout.warnings);
    for name in &layout.link_names {
        if !layout.targets.contains_key(name) {
            warnings.push(format!("link to missing target {name:?}"));
        }
    }
    for line in &layout.headings {
        rom.extend(line.to_le_bytes());
    }
    rom.extend(u32::MAX.to_le_bytes());
    rom.extend(&opts.heading_table_tail);
    { let a = addr(&rom); put(&mut rom, 0x4C, a); }
    for &v in &layout.volumes {
        rom.extend(v.to_le_bytes());
    }
    rom.extend(u32::MAX.to_le_bytes());
    rom.extend(&opts.volume_table_tail);

    // Text.
    { let a = addr(&rom); put(&mut rom, 0x34, a); }
    for (data, _) in &compressed {
        rom.extend(data);
    }
    align4(&mut rom, 0);

    // Glyphs: ASCII 0x20–0x7F, then the extra characters.
    let fonts = Fonts::new(font, &opts.typesetting);
    { let a = addr(&rom); put(&mut rom, 0x28, a); }
    for c in (0x20u8..=0x7F).map(char::from).chain(layout.glyphs.extra.iter().copied()) {
        rom.extend(fonts.glyph(drawn_as(c)).record());
    }
    align4(&mut rom, 0);

    // Pictures.
    { let a = addr(&rom); put(&mut rom, 0x58, a); }
    let mut pic_offset = 0u32;
    for (_, p) in &layout.pictures {
        rom.extend(pic_offset.to_le_bytes());
        pic_offset += p.record.len() as u32;
    }
    { let a = addr(&rom); put(&mut rom, 0x5C, a); }
    for (_, p) in &layout.pictures {
        rom.extend(&p.record);
    }
    align4(&mut rom, 0);
    put(&mut rom, 0x60, layout.pictures.len() as u32);

    // Links: the target line of each link number (the first `~t` of that
    // name), −1 if there is none.
    { let a = addr(&rom); put(&mut rom, 0x64, a); }
    for name in &layout.link_names {
        rom.extend(layout.targets.get(name).copied().unwrap_or(u32::MAX).to_le_bytes());
    }

    // Songs: offsets (from +0x80), the songs, then the instruments.
    { let a = addr(&rom); put(&mut rom, 0x7C, a); }
    let mut song_offset = 0u32;
    for (_, s) in &layout.songs {
        rom.extend(song_offset.to_le_bytes());
        song_offset += 1 + s.midi.len() as u32;
    }
    { let a = addr(&rom); put(&mut rom, 0x80, a); }
    for (_, s) in &layout.songs {
        rom.extend(s.record());
    }
    align4(&mut rom, 0);
    put(&mut rom, 0x84, layout.songs.len() as u32);
    if layout.songs.is_empty() || ours {
        // This project's reader has instruments of its own.
        put(&mut rom, 0x88, 0);
        put(&mut rom, 0x8C, 0);
    } else {
        let inst = opts.instruments.as_deref().ok_or_else(|| {
            Error::Format("the book has songs but no instrument file (Makebook's midiinst.dat) was given".into())
        })?;
        if inst.len() < INSTRUMENT_TABLE_LEN {
            return Err(Error::Format("the instrument file is too short".into()));
        }
        let a = addr(&rom);
        put(&mut rom, 0x88, a);
        put(&mut rom, 0x8C, a + INSTRUMENT_TABLE_LEN as u32);
        rom.extend(inst);
        align4(&mut rom, 0);
    }

    // Music records: splash, cover, the `~mt` lines, and an end record.
    { let a = addr(&rom); put(&mut rom, 0x90, a); }
    let record = |rom: &mut Vec<u8>, r: Option<(u32, u32)>| match r {
        Some((line, song)) => [line, 0, song].iter().for_each(|v| rom.extend(v.to_le_bytes())),
        None => rom.extend([0xFF; 12]),
    };
    record(&mut rom, layout.splash_song.map(|s| (0, s)));
    record(&mut rom, layout.cover_song.map(|s| (0, s)));
    for &r in &layout.text_music {
        record(&mut rom, Some(r));
    }
    record(&mut rom, None);
    align4(&mut rom, 0);

    if ours {
        // The `~i` line + 1 (0: none), for this project's reader. Where
        // Makebook keeps it isn't known; its template leaves +0x98 unused.
        put(&mut rom, 0x98, layout.index_line.map_or(0, |l| l + 1));
    }
    if !opts.splashes.is_empty() {
        let table = rom.len();
        put(&mut rom, 0x50, ROM_BASE + table as u32);
        put(&mut rom, 0x54, opts.splashes.len() as u32);
        rom.resize(table + 4 * opts.splashes.len(), 0);
        for (i, s) in opts.splashes.iter().enumerate() {
            let at = ROM_BASE + rom.len() as u32;
            rom[table + 4 * i..table + 4 * i + 4].copy_from_slice(&at.to_le_bytes());
            for v in [s.image.width as u16, s.image.height as u16, s.frames, 1] {
                rom.extend(v.to_le_bytes());
            }
            let pixels: Vec<u8> = s.image.bgr555().iter().flat_map(|p| p.to_le_bytes()).collect();
            rom.extend(super::lz77::compress(&pixels));
        }
    }

    // Configuration.
    // Line height: Makebook adds font header byte 10 (0 in every known font).
    put(&mut rom, 0x08, u32::from(font.height) + u32::from(font.reserved[0]));
    put(&mut rom, 0x0C, 0x15);
    put(&mut rom, 0x10, u32::from(opts.scroll_language));
    put(&mut rom, 0x38, lines.len() as u32);
    // Unregistered values, as the unregistered Makebook writes them.
    put(&mut rom, 0x6C, u32::MAX);
    put(&mut rom, 0x70, 0x1234_5678);
    put(&mut rom, 0x74, 0x1234_5678);
    put(&mut rom, 0x78, 0x9ABC_DEF0);
    let name = opts.user_name.as_bytes();
    let name_at = TABLE + 0xA0;
    rom[name_at..name_at + 0x20].fill(0);
    rom[name_at..name_at + name.len().min(0x1F)].copy_from_slice(&name[..name.len().min(0x1F)]);
    pascal(&mut rom, TABLE + 0x100, &title_bytes);
    pascal(&mut rom, TABLE + 0x200, &author_bytes);

    // Cartridge header: title, game code and maker code as one 18-byte
    // space-padded field, then the checksum.
    let mut title = [b' '; 18];
    for (t, c) in title.iter_mut().zip(opts.cart_title.bytes()) {
        *t = c;
    }
    rom[0xA0..0xB2].copy_from_slice(&title);
    let sum = rom[0xA0..0xBD].iter().fold(0u8, |a, &b| a.wrapping_add(b));
    rom[0xBD] = 0u8.wrapping_sub(sum).wrapping_sub(0x19);

    if opts.pad_to_power_of_two {
        rom.resize(rom.len().next_power_of_two(), 0);
    }
    Ok(Built { rom, lines, warnings, glyph_limit: layout.glyphs.limit, glyphs: layout.glyphs.extra })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_paragraphs_and_markup() {
        let p = parse("~vA b\nc\n\n\n~g{x}D~/g~t{x}\n", 2);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].blank_after, 1);
        assert_eq!(p[0].items[0], Item::Volume);
        assert!(p[0].items.contains(&Item::Space));
        assert_eq!(p[1].items[0], Item::LinkStart("x".into()));
        assert_eq!(p[1].items[2], Item::LinkEnd);
        assert_eq!(p[1].items[3], Item::Target("x".into()));
    }
}
