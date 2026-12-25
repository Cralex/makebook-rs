//! Makebook bitmap fonts (`.gbf`).
//!
//! See `docs/formats.md` for the byte layout. Two versions exist:
//!
//! * **v1** (Makebook 4.x): 65,536 glyphs indexed by Unicode code point,
//!   each up to 16×16 pixels.
//! * **v0** (Makebook 2.x): 224 Western glyphs (code 0x20–0xFF) or 2,446
//!   Korean glyphs, each up to 8×8 pixels. Read-only; converted to v1 on load.

use std::io::{Read, Write};

use crate::Error;

/// File signature at the start of every `.gbf` file.
pub const SIGNATURE: &[u8; 6] = b"MBFONT";
/// Size of the file header in bytes.
pub const HEADER_LEN: usize = 32;
/// Number of glyph slots in a v1 font (one per UTF-16 code unit).
pub const GLYPH_COUNT: usize = 0x1_0000;
/// Size of one glyph record in a v1 font.
pub const GLYPH_LEN: usize = 33;
/// Maximum glyph width and height in pixels.
pub const MAX_SIZE: u8 = 16;

/// Bit in the width byte marking a combining (non-spacing) glyph, drawn
/// over the previous character without advancing the pen.
const COMBINING_FLAG: u8 = 0x80;

const V0_GLYPH_LEN: usize = 9;
const V0_WESTERN_FIRST: u32 = 0x20;
const V0_WESTERN_COUNT: usize = 224;

/// One glyph: a 16×16 bitmap plus its advance width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Glyph {
    /// Advance width in pixels (0–127).
    pub width: u8,
    /// Drawn over the previous glyph without advancing (Hebrew points, etc.).
    pub combining: bool,
    /// Pixel rows, top to bottom. Bit 15 is the leftmost pixel.
    pub rows: [u16; 16],
}

impl Glyph {
    /// Whether the pixel at (`x`, `y`) is set. Out-of-range coordinates are unset.
    pub fn pixel(&self, x: u8, y: u8) -> bool {
        x < MAX_SIZE && y < MAX_SIZE && self.rows[y as usize] & (0x8000 >> x) != 0
    }

    /// Set or clear the pixel at (`x`, `y`). Out-of-range coordinates are ignored.
    pub fn set_pixel(&mut self, x: u8, y: u8, on: bool) {
        if x < MAX_SIZE && y < MAX_SIZE {
            let bit = 0x8000 >> x;
            let row = &mut self.rows[y as usize];
            if on { *row |= bit } else { *row &= !bit }
        }
    }

    fn from_v1(b: &[u8]) -> Self {
        let mut rows = [0u16; 16];
        for (r, pair) in rows.iter_mut().zip(b[1..].chunks_exact(2)) {
            *r = u16::from_be_bytes([pair[0], pair[1]]);
        }
        Glyph { width: b[0] & !COMBINING_FLAG, combining: b[0] & COMBINING_FLAG != 0, rows }
    }

    /// The glyph's 33-byte record, as stored in v1 fonts and GBA books.
    pub fn record(&self) -> [u8; GLYPH_LEN] {
        let mut out = [0u8; GLYPH_LEN];
        self.to_v1(&mut out);
        out
    }

    fn to_v1(self, out: &mut [u8]) {
        out[0] = (self.width & !COMBINING_FLAG) | if self.combining { COMBINING_FLAG } else { 0 };
        for (r, pair) in self.rows.iter().zip(out[1..].chunks_exact_mut(2)) {
            pair.copy_from_slice(&r.to_be_bytes());
        }
    }

    fn from_v0(b: &[u8]) -> Self {
        let mut rows = [0u16; 16];
        for (r, &byte) in rows.iter_mut().zip(&b[1..9]) {
            *r = u16::from(byte) << 8;
        }
        Glyph { width: b[0], combining: false, rows }
    }
}

/// A Makebook font.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Font {
    /// Display name, at most 16 bytes of Latin-1 when saved.
    pub name: String,
    /// Line height in pixels (6–16 on GBA, 8 on GB).
    pub height: u8,
    /// Header byte 8: in v0 the fixed pitch (0 = proportional). Always 0 in
    /// the 4.92 fonts; kept for round-tripping.
    pub fixed_width: u8,
    /// Header bytes 10–15. Bytes 14–15 appear to be a mask of supported
    /// code pages (added in 4.3); meaning not yet decoded. Kept verbatim.
    pub reserved: [u8; 6],
    /// Glyphs indexed by code point, always `GLYPH_COUNT` long.
    pub glyphs: Vec<Glyph>,
}

impl Default for Font {
    fn default() -> Self {
        Font::new("", 8)
    }
}

impl Font {
    /// `text` with spaces in front to center it on a screen `width` pixels
    /// wide, as Makebook's "Centralise Title" button does: the text is
    /// trimmed, and (width − text width) / space width / 2 spaces go in
    /// front (none if the text is too wide).
    pub fn center(&self, text: &str, width: u32) -> String {
        let text = text.trim();
        let w = |c: char| self.glyph(c).map_or(0, |g| u32::from(g.width));
        let (text_width, space) = (text.chars().map(w).sum::<u32>(), w(' '));
        let n = if space == 0 || text_width >= width { 0 } else { (width - text_width) / space / 2 };
        format!("{}{text}", " ".repeat(n as usize))
    }

    /// An empty v1 font.
    pub fn new(name: &str, height: u8) -> Self {
        Font {
            name: name.to_owned(),
            height,
            fixed_width: 0,
            reserved: [0; 6],
            glyphs: vec![Glyph::default(); GLYPH_COUNT],
        }
    }

    /// The glyph for a character, if it is in the Basic Multilingual Plane.
    pub fn glyph(&self, c: char) -> Option<&Glyph> {
        self.glyphs.get(c as usize)
    }

    /// Move glyphs: each `(from, to)` pair puts `from`'s glyph at `to`, and
    /// a `from` that isn't also a `to` is left empty. For example, to turn
    /// a font that draws italic letters in place of accented ones into an
    /// italic font. Characters outside the Basic Multilingual Plane are
    /// ignored.
    pub fn remap(&mut self, pairs: &[(char, char)]) {
        let moved: Vec<(usize, Glyph)> =
            pairs.iter().filter_map(|&(from, to)| Some((to as usize, *self.glyph(from)?))).collect();
        for &(from, _) in pairs {
            if let Some(g) = self.glyphs.get_mut(from as usize) {
                *g = Glyph::default();
            }
        }
        for (to, g) in moved {
            if let Some(slot) = self.glyphs.get_mut(to) {
                *slot = g;
            }
        }
    }

    /// Empty the glyphs of the characters in `range` (code points).
    pub fn clear(&mut self, range: std::ops::RangeInclusive<u32>) {
        for c in range {
            if let Some(g) = self.glyphs.get_mut(c as usize) {
                *g = Glyph::default();
            }
        }
    }

    /// Parse a v0 or v1 `.gbf` file.
    pub fn parse(data: &[u8]) -> Result<Self, Error> {
        if data.len() < HEADER_LEN || &data[..6] != SIGNATURE {
            return Err(Error::Format("not a Makebook font (missing MBFONT signature)".into()));
        }
        let version = u16::from_le_bytes([data[6], data[7]]);
        let name = decode_name(&data[16..32]);
        let mut reserved = [0u8; 6];
        reserved.copy_from_slice(&data[10..16]);
        let body = &data[HEADER_LEN..];

        match version {
            1 => {
                if body.len() != GLYPH_COUNT * GLYPH_LEN {
                    return Err(Error::Format(format!(
                        "v1 font should have {} bytes of glyphs, found {}",
                        GLYPH_COUNT * GLYPH_LEN,
                        body.len()
                    )));
                }
                Ok(Font {
                    name,
                    height: data[9],
                    fixed_width: data[8],
                    reserved,
                    glyphs: body.chunks_exact(GLYPH_LEN).map(Glyph::from_v1).collect(),
                })
            }
            0 => {
                let font_type = data[9];
                if font_type != 0 {
                    // Korean v0 fonts index glyphs through the 2.x Korean
                    // .gfd table, which we don't support yet.
                    return Err(Error::Unsupported(format!("v0 font type {font_type} (Korean)")));
                }
                if body.len() < V0_WESTERN_COUNT * V0_GLYPH_LEN {
                    return Err(Error::Format("v0 Western font is truncated".into()));
                }
                let mut font = Font { fixed_width: data[8], reserved, ..Font::new(&name, 8) };
                for (i, g) in body.chunks_exact(V0_GLYPH_LEN).take(V0_WESTERN_COUNT).enumerate() {
                    font.glyphs[V0_WESTERN_FIRST as usize + i] = Glyph::from_v0(g);
                }
                Ok(font)
            }
            v => Err(Error::Unsupported(format!("font format version {v}"))),
        }
    }

    /// Read a font from any reader.
    pub fn read_from(mut r: impl Read) -> Result<Self, Error> {
        let mut data = Vec::new();
        r.read_to_end(&mut data)?;
        Self::parse(&data)
    }

    /// Serialize as a v1 `.gbf` file.
    pub fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        if self.glyphs.len() != GLYPH_COUNT {
            return Err(Error::Format(format!("font must have {GLYPH_COUNT} glyphs")));
        }
        let mut out = vec![0u8; HEADER_LEN + GLYPH_COUNT * GLYPH_LEN];
        out[..6].copy_from_slice(SIGNATURE);
        out[6..8].copy_from_slice(&1u16.to_le_bytes());
        out[8] = self.fixed_width;
        out[9] = self.height;
        out[10..16].copy_from_slice(&self.reserved);
        out[16..32].copy_from_slice(&encode_name(&self.name)?);
        for (g, chunk) in self.glyphs.iter().zip(out[HEADER_LEN..].chunks_exact_mut(GLYPH_LEN)) {
            g.to_v1(chunk);
        }
        Ok(out)
    }

    /// Write as a v1 `.gbf` file.
    pub fn write_to(&self, mut w: impl Write) -> Result<(), Error> {
        w.write_all(&self.to_bytes()?)?;
        Ok(())
    }
}

/// Names are stored in 16 bytes, space-padded (some 2.x fonts end in NUL).
fn decode_name(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    b[..end].iter().map(|&c| char::from(c)).collect::<String>().trim_end().to_owned()
}

fn encode_name(name: &str) -> Result<[u8; 16], Error> {
    let mut out = [b' '; 16];
    let bytes: Vec<u8> = name
        .chars()
        .map(|c| u8::try_from(u32::from(c)).map_err(|_| Error::Format(format!("font name {name:?} is not Latin-1"))))
        .collect::<Result<_, _>>()?;
    if bytes.len() > 16 {
        return Err(Error::Format(format!("font name {name:?} is longer than 16 bytes")));
    }
    out[..bytes.len()].copy_from_slice(&bytes);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_new_font() {
        let mut f = Font::new("Test", 12);
        f.glyphs['A' as usize].width = 5;
        f.glyphs['A' as usize].set_pixel(0, 0, true);
        f.glyphs[0x05B0].combining = true;
        let bytes = f.to_bytes().unwrap();
        assert_eq!(bytes.len(), 2_162_720);
        let g = Font::parse(&bytes).unwrap();
        assert_eq!(g, f);
        assert!(g.glyph('A').unwrap().pixel(0, 0));
        assert!(!g.glyph('A').unwrap().pixel(1, 0));
    }

    #[test]
    fn rejects_long_name() {
        assert!(Font::new("seventeen chars!!", 8).to_bytes().is_err());
    }

    #[test]
    fn rejects_garbage() {
        assert!(Font::parse(b"not a font at all, definitely not").is_err());
    }
}
