//! Fonts as text art, as `makebook font show` prints glyphs, so a font can
//! be drawn and kept in a text editor (and in version control):
//!
//! ```text
//! name: Pocket 8
//! height: 8
//!
//! U+0041 'A' width 5
//!   ·██··
//!   █··█·
//! ```
//!
//! A glyph is a line `U+XXXX`, anything (the character, for reading), and
//! `width N` (its advance), optionally ending `(combining)`; then the font's
//! `height` rows, indented, `█` or `#` for a pixel and `·` or `.` for none.
//! A row may be shorter than the width (the rest is empty) or longer, up to
//! 16 pixels. Lines starting `;` are comments; blank lines are ignored.

use crate::bdf::Imported;
use crate::font::{Font, Glyph, MAX_SIZE};
use crate::Error;

/// Whether `text` looks like a font in text art (rather than BDF).
pub fn is_art(text: &str) -> bool {
    text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with(';')).is_some_and(|l| l.starts_with("name:") || l.starts_with("height:") || l.starts_with("U+"))
}

/// Read a font drawn as text art.
pub fn import(text: &str, name: Option<String>) -> Result<Imported, Error> {
    let bad = |n: usize, why: &str| Error::Format(format!("line {n}: {why}"));
    let mut lines = text.lines().enumerate().map(|(i, l)| (i + 1, l)).filter(|(_, l)| !l.trim().is_empty() && !l.trim_start().starts_with(';')).peekable();
    let (mut font_name, mut height) = (None, None);
    while let Some(&(n, l)) = lines.peek() {
        let l = l.trim();
        if let Some(v) = l.strip_prefix("name:") {
            font_name = Some(v.trim().to_owned());
        } else if let Some(v) = l.strip_prefix("height:") {
            let h: u8 = v.trim().parse().map_err(|_| bad(n, "bad height"))?;
            if !(1..=MAX_SIZE).contains(&h) {
                return Err(bad(n, "the height must be 1 to 16"));
            }
            height = Some(h);
        } else {
            break;
        }
        lines.next();
    }
    let height = height.ok_or_else(|| Error::Format("no `height:` line".into()))?;
    let mut font = Font::new(&name.or(font_name).unwrap_or_else(|| "Untitled".into()), height);
    let mut glyphs = 0;
    while let Some((n, l)) = lines.next() {
        let l = l.trim();
        let hex = l.strip_prefix("U+").ok_or_else(|| bad(n, "expected `U+XXXX ... width N`"))?;
        let hex: String = hex.chars().take_while(char::is_ascii_hexdigit).collect();
        let code = u32::from_str_radix(&hex, 16).map_err(|_| bad(n, "bad code point"))?;
        let c = char::from_u32(code).filter(|&c| (c as usize) < crate::font::GLYPH_COUNT).ok_or_else(|| bad(n, "only characters up to U+FFFF"))?;
        let width: u8 = l
            .split_once("width ")
            .and_then(|(_, w)| w.split_whitespace().next())
            .and_then(|w| w.parse().ok())
            .filter(|&w| w <= 127)
            .ok_or_else(|| bad(n, "expected `width N` (0 to 127)"))?;
        let mut g = Glyph { width, combining: l.ends_with("(combining)"), rows: [0; 16] };
        for y in 0..height {
            let (n, row) = lines.next().ok_or_else(|| bad(n, "the glyph's rows are cut short"))?;
            let row = row.trim();
            if row.starts_with("U+") {
                return Err(bad(n, &format!("the glyph above has {y} rows, not {height}")));
            }
            for (x, p) in row.chars().enumerate() {
                let on = match p {
                    '█' | '#' => true,
                    '·' | '.' => false,
                    _ => return Err(bad(n, &format!("unexpected {p:?} in a row"))),
                };
                if x >= usize::from(MAX_SIZE) {
                    return Err(bad(n, "a row is over 16 pixels"));
                }
                g.set_pixel(x as u8, y, on);
            }
        }
        if font.glyphs[c as usize] != Glyph::default() {
            return Err(bad(n, &format!("U+{code:04X} is drawn twice")));
        }
        font.glyphs[c as usize] = g;
        glyphs += 1;
    }
    Ok(Imported { font, glyphs, warnings: Vec::new() })
}

/// The glyphs of `chars` as text art, with the font's name and height: what
/// [`import`] reads.
pub fn export(font: &Font, chars: impl IntoIterator<Item = char>) -> String {
    let mut out = format!("name: {}\nheight: {}\n", font.name, font.height);
    for c in chars {
        let Some(g) = font.glyph(c) else { continue };
        let shown = if c.is_control() || c == '\u{A0}' || c == '\u{AD}' { String::new() } else { format!(" {c:?}") };
        out += &format!("\nU+{:04X}{shown} width {}{}\n", c as u32, g.width, if g.combining { " (combining)" } else { "" });
        let cols = (0..MAX_SIZE).rev().find(|&x| (0..font.height).any(|y| g.pixel(x, y))).map_or(0, |x| x + 1).max(g.width.min(MAX_SIZE)).max(1);
        for y in 0..font.height {
            let row: String = (0..cols).map(|x| if g.pixel(x, y) { '█' } else { '·' }).collect();
            out += &format!("  {row}\n");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn art_reads_back_what_it_writes() {
        let text = "name: Test\nheight: 3\n; a comment\n\nU+0041 'A' width 4\n  ·█·\n  █·█\n  ###\n\nU+0301 width 0 (combining)\n  █\n  .\n  .\n";
        assert!(is_art(text));
        let f = import(text, None).unwrap().font;
        assert_eq!((f.name.as_str(), f.height), ("Test", 3));
        let a = f.glyph('A').unwrap();
        assert_eq!(a.width, 4);
        assert!(a.pixel(1, 0) && !a.pixel(0, 0) && a.pixel(2, 2));
        assert!(f.glyph('\u{301}').unwrap().combining);
        let again = import(&export(&f, ['A', '\u{301}']), None).unwrap().font;
        assert_eq!(again.glyph('A'), f.glyph('A'));
        assert_eq!(again.glyph('\u{301}'), f.glyph('\u{301}'));
    }

    #[test]
    fn art_says_what_is_wrong() {
        assert!(import("height: 2\nU+0041 width 3\n  #\n", None).is_err(), "too few rows");
        assert!(import("height: 1\nU+0041 width 3\n  x\n", None).is_err(), "a bad pixel");
        assert!(import("U+0041 width 3\n  #\n", None).is_err(), "no height");
    }
}
