//! Drawing lines of a book into a 15-bit frame buffer.

use crate::book::{Book, Pixels};

/// A BGR555 colour.
pub type Colour = u16;

pub const fn rgb(r: u8, g: u8, b: u8) -> Colour {
    ((b as u16 >> 3) << 10) | ((g as u16 >> 3) << 5) | (r as u16 >> 3)
}

/// A rectangle of pixels: `px[y * stride + x]`.
pub struct Frame<'f> {
    pub px: &'f mut [Colour],
    pub stride: usize,
    pub width: i32,
    pub height: i32,
}

impl Frame<'_> {
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: Colour) {
        let (x0, y0) = (x.max(0), y.max(0));
        let (x1, y1) = ((x + w).min(self.width), (y + h).min(self.height));
        for yy in y0..y1 {
            let row = yy as usize * self.stride;
            self.px[row + x0 as usize..row + x1.max(x0) as usize].fill(c);
        }
    }

    fn set(&mut self, x: i32, y: i32, c: Colour) {
        if x >= 0 && y >= 0 && x < self.width && y < self.height {
            self.px[y as usize * self.stride + x as usize] = c;
        }
    }
}

/// The colours a page is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scheme {
    pub text: Colour,
    pub paper: Colour,
    pub link: Colour,
    pub bar_text: Colour,
    pub bar: Colour,
}

/// The colour schemes the reader offers.
pub const SCHEMES: [Scheme; 4] = [
    // Ink on paper.
    Scheme { text: rgb(24, 24, 24), paper: rgb(248, 244, 232), link: rgb(24, 72, 176), bar_text: rgb(248, 244, 232), bar: rgb(64, 56, 48) },
    // White on black.
    Scheme { text: rgb(224, 224, 224), paper: rgb(0, 0, 0), link: rgb(120, 168, 248), bar_text: rgb(0, 0, 0), bar: rgb(168, 168, 168) },
    // Sepia.
    Scheme { text: rgb(72, 48, 24), paper: rgb(232, 216, 176), link: rgb(160, 48, 24), bar_text: rgb(232, 216, 176), bar: rgb(112, 80, 48) },
    // Night: dim amber on black.
    Scheme { text: rgb(200, 136, 40), paper: rgb(0, 0, 0), link: rgb(232, 184, 96), bar_text: rgb(0, 0, 0), bar: rgb(120, 80, 24) },
];

/// The schemes' names, for the settings screen.
pub const SCHEME_NAMES: [&[u8]; 4] = [b"Ink", b"White on black", b"Sepia", b"Night"];

/// One item of a stored line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// Glyph index in the book's table.
    Glyph(usize),
    /// Move the pen to x.
    Pen(u32),
    /// Strip `strip` of picture `picture`.
    Picture { picture: u32, strip: u32 },
    /// A link to target `n` (or a song when `song`) starts.
    LinkStart { n: u32, song: bool },
    LinkEnd,
}

/// The items of a stored line, in order.
pub struct Items<'a> {
    line: &'a [u8],
}

pub fn items(line: &[u8]) -> Items<'_> {
    Items { line }
}

impl Iterator for Items<'_> {
    type Item = Item;

    fn next(&mut self) -> Option<Item> {
        loop {
            let l = self.line;
            let (item, used) = match *l.first()? {
                0x01 => (l.get(1).map(|&x| Item::Pen(x.into())), 2),
                0x03 => (
                    l.get(1..4).map(|b| Item::Picture { picture: u32::from(u16::from_le_bytes([b[0], b[1]])), strip: b[2].into() }),
                    4,
                ),
                0x04 => match l.get(1) {
                    Some(0) => (Some(Item::LinkEnd), 2),
                    Some(&kind) => (
                        l.get(2..6).map(|b| Item::LinkStart { n: u32::from_be_bytes([b[0], b[1], b[2], b[3]]), song: kind == 2 }),
                        6,
                    ),
                    None => (None, 1),
                },
                p @ 0x80..=0x8F => (l.get(1).map(|&n| Item::Glyph(0x60 + usize::from(p & 0x0F) * 256 + usize::from(n))), 2),
                b @ 0x20..=0x7F => (Some(Item::Glyph(usize::from(b) - 0x20)), 1),
                _ => (None, 1),
            };
            self.line = l.get(used..).unwrap_or(&[]);
            if item.is_some() {
                return item;
            }
        }
    }
}

/// The width of a string in the book's encoding (title, author).
pub fn width(book: &Book, s: &[u8]) -> i32 {
    let mut x = 0;
    for item in items(s) {
        match item {
            Item::Glyph(g) => {
                let g = book.glyph(g);
                if !g.combining {
                    x += g.width as i32;
                }
            }
            Item::Pen(p) => x = p as i32,
            _ => {}
        }
    }
    x
}

/// Where a link is drawn on a line, for the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkSpan {
    pub n: u32,
    pub song: bool,
    pub x0: i32,
    pub x1: i32,
}

/// Letters start this far right of a line's left edge, leaving a pixel of
/// paper between the text and the screen's edge, as Makebook's readers do.
/// Pictures are not moved: the builder places them on the whole width.
pub const TEXT_LEFT: i32 = 1;

/// Draw stored line `line` with its top at `y`, `rows` pixel rows tall,
/// after filling that band with the paper colour. `top_row` skips rows of
/// the line (for a line cut by the top of the text area). Links are drawn
/// in the link colour; their spans go to `links`, as many as fit.
#[allow(clippy::too_many_arguments)]
pub fn draw_line(
    book: &Book,
    line: &[u8],
    f: &mut Frame,
    x0: i32,
    y: i32,
    top_row: i32,
    rows: i32,
    s: &Scheme,
    links: &mut [Option<LinkSpan>],
) {
    f.fill(x0, y, f.width - x0, rows, s.paper);
    let lh = book.line_height() as i32;
    let glyph_rows = lh.min(16);
    let mut pen = 0i32;
    let mut colour = s.text;
    let mut open: Option<LinkSpan> = None;
    for slot in links.iter_mut() {
        *slot = None;
    }
    let mut next_slot = 0;
    let mut close = |span: LinkSpan, links: &mut [Option<LinkSpan>]| {
        if let Some(slot) = links.get_mut(next_slot) {
            *slot = Some(span);
            next_slot += 1;
        }
    };
    for item in items(line) {
        match item {
            Item::Pen(x) => pen = x as i32,
            Item::Glyph(g) => {
                let g = book.glyph(g);
                for r in top_row.max(0)..glyph_rows.min(top_row + rows) {
                    let bits = g.row(r as usize);
                    if bits == 0 {
                        continue;
                    }
                    for dx in 0..16 {
                        if bits & (0x8000 >> dx) != 0 {
                            f.set(x0 + TEXT_LEFT + pen + dx, y + r - top_row, colour);
                        }
                    }
                }
                if !g.combining {
                    pen += g.width as i32;
                }
                if let Some(o) = open.as_mut() {
                    o.x1 = x0 + TEXT_LEFT + pen;
                }
            }
            Item::Picture { picture, strip } => {
                if let Some(p) = book.picture(picture) {
                    draw_strip(f, &p, x0 + pen, y, strip as i32 * lh + top_row.max(0), rows.min(lh - top_row.max(0)), s);
                    pen += p.width as i32;
                }
            }
            Item::LinkStart { n, song } => {
                if let Some(o) = open.take() {
                    close(o, links);
                }
                let x = x0 + TEXT_LEFT + pen;
                open = Some(LinkSpan { n, song, x0: x, x1: x });
                colour = s.link;
            }
            Item::LinkEnd => {
                if let Some(o) = open.take() {
                    close(o, links);
                }
                colour = s.text;
            }
        }
    }
    if let Some(o) = open.take() {
        close(o, links);
    }
}

/// Rows `from..from + rows` of a picture, drawn with their top at `y`.
fn draw_strip(f: &mut Frame, p: &crate::book::Picture, x: i32, y: i32, from: i32, rows: i32, s: &Scheme) {
    for r in 0..rows {
        let py = from + r;
        if py < 0 || py >= p.height as i32 {
            continue;
        }
        match p.pixels {
            Pixels::Bgr555(data) => {
                for px in 0..p.width as i32 {
                    let i = 2 * (py as usize * p.width as usize + px as usize);
                    if let Some(b) = data.get(i..i + 2) {
                        f.set(x + px, y + r, u16::from_le_bytes([b[0], b[1]]));
                    }
                }
            }
            Pixels::Jpeg => {
                // Not decoded: a frame where the picture would be.
                let edge = py == 0 || py == p.height as i32 - 1;
                for px in 0..p.width as i32 {
                    if edge || px == 0 || px == p.width as i32 - 1 {
                        f.set(x + px, y + r, s.text);
                    }
                }
            }
        }
    }
}

/// Draw a string in the book's encoding with its top-left at (x, y),
/// clipped to the frame.
pub fn draw_text(book: &Book, text: &[u8], f: &mut Frame, x: i32, y: i32, colour: Colour) {
    let rows = (book.line_height() as i32).min(16);
    let mut pen = x;
    for item in items(text) {
        match item {
            Item::Glyph(g) => {
                let g = book.glyph(g);
                for r in 0..rows {
                    let bits = g.row(r as usize);
                    for dx in 0..16 {
                        if bits & (0x8000 >> dx) != 0 {
                            f.set(pen + dx, y + r, colour);
                        }
                    }
                }
                if !g.combining {
                    pen += g.width as i32;
                }
            }
            Item::Pen(p) => pen = x + p as i32,
            _ => {}
        }
    }
}
