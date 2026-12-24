//! Italic text, which Makebook doesn't have.
//!
//! The reader draws whatever glyph the book's table holds for each glyph
//! number, so an italic letter is a glyph of its own. Italic markup is
//! applied to the text before layout: each italic character becomes a code
//! of its own, U+F0000 plus the character, in a private-use plane no text
//! or Makebook font uses. Layout then measures and numbers it like any other
//! character, and its glyph comes from the italic font, or failing that is
//! the regular glyph slanted. A character whose italic glyph is the same as
//! its regular one (most punctuation) stays regular, so it costs no glyph.
//!
//! Markup: `~*` starts italics and `~/*` ends them. With Markdown italics
//! on, `*text*` and `_text_` are italic too (`**text**` is bold, which is
//! read as plain text), and a backslash before punctuation makes it
//! literal. Italics end at a blank line whatever the markup.

use crate::font::{Font, Glyph};

/// Italic settings for a book.
#[derive(Clone, Debug, Default)]
pub struct Italics {
    /// Italic glyphs, at the code points of the characters they draw.
    /// Characters it leaves empty are drawn slanted. `None`: all slanted.
    pub font: Option<Font>,
    /// Read Markdown's `*text*` and `_text_` as italics.
    pub markdown: bool,
}

/// Where italic codes start.
const BASE: u32 = 0xF0000;

/// The italic code for a character from the Basic Multilingual Plane.
pub fn italic(c: char) -> Option<char> {
    let c = u32::from(c);
    if c < 0x10000 { char::from_u32(BASE + c) } else { None }
}

/// A character without its italics, and whether it had them.
pub fn plain(c: char) -> (char, bool) {
    match u32::from(c).checked_sub(BASE) {
        Some(p) if p < 0x10000 => (char::from_u32(p).unwrap_or(c), true),
        _ => (c, false),
    }
}

/// Characters that take italics: letters, digits and punctuation of the
/// scripts italics are used with (Latin, Greek, Cyrillic, general
/// punctuation). Spaces, and Hebrew, Arabic and CJK, stay as they are.
fn takes_italics(c: char) -> bool {
    !c.is_whitespace()
        && !c.is_control()
        && matches!(u32::from(c), 0x21..=0x058F | 0x1D00..=0x1FFF | 0x2010..=0x205E | 0x20A0..=0x20CF | 0x2100..=0x214F)
}

/// The regular font and, if given, an italic one.
#[derive(Clone, Copy)]
pub struct Fonts<'a> {
    pub regular: &'a Font,
    pub italic: Option<&'a Font>,
}

impl Fonts<'_> {
    /// The glyph a layout character is drawn with.
    pub fn glyph(&self, c: char) -> Glyph {
        let (c, is_italic) = plain(c);
        let regular = self.regular.glyph(c).copied().unwrap_or_default();
        if !is_italic {
            return regular;
        }
        match self.italic.and_then(|f| f.glyph(c)) {
            Some(g) if !is_missing(g) => *g,
            _ => slant(&regular, self.regular.height),
        }
    }

    /// Whether `c` in italics looks different from `c`.
    fn italic_differs(&self, c: char) -> bool {
        italic(c).is_some_and(|i| self.glyph(i) != self.glyph(c))
    }
}

/// A glyph the font leaves empty.
fn is_missing(g: &Glyph) -> bool {
    g.width == 0 && g.rows.iter().all(|&r| r == 0)
}

/// The glyph leaned to the right: rows above the baseline (taken as three
/// quarters of the way down) move right by one pixel for every four, and
/// the advance grows by one.
pub fn slant(g: &Glyph, height: u8) -> Glyph {
    if is_missing(g) || g.combining {
        return *g;
    }
    let base = usize::from(height) * 3 / 4;
    let mut out = *g;
    for (y, row) in out.rows.iter_mut().enumerate() {
        *row >>= base.saturating_sub(y) / 4;
    }
    out.width = g.width.saturating_add(1);
    out
}

/// Apply italic markup: return the text with the markup removed and each
/// italic character replaced by its italic code. Markup inside other
/// tilde codes (such as a picture's file name) is left alone.
pub(crate) fn apply(text: &str, markdown: bool, fonts: &Fonts) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut tilde = false;
    // An open Markdown span: its delimiter and run length.
    let mut span: Option<(char, usize)> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' && blank_line_follows(&chars, i) {
            (tilde, span) = (false, None);
        }
        if c == '~' {
            if let Some(end) = crate::gba::build::tag_end(&chars, i) {
                out.extend(&chars[i..end]);
                i = end;
                continue;
            }
            if chars.get(i + 1) == Some(&'*') {
                tilde = true;
                i += 2;
                continue;
            }
            if chars.get(i + 1) == Some(&'/') && chars.get(i + 2) == Some(&'*') {
                tilde = false;
                i += 3;
                continue;
            }
        }
        if markdown && c == '\\' && chars.get(i + 1).is_some_and(|n| n.is_ascii_punctuation()) {
            push(&mut out, chars[i + 1], tilde || span.is_some_and(|s| s.1 != 2), fonts);
            i += 2;
            continue;
        }
        if markdown && (c == '*' || c == '_') {
            let run = chars[i..].iter().take_while(|&&d| d == c).count();
            match span {
                Some((d, n)) if d == c && n == run && closes(&chars, i, run) => {
                    span = None;
                    i += run;
                    continue;
                }
                None if run <= 3 && opens(&chars, i, run) && closer_ahead(&chars, i, run) => {
                    span = Some((c, run));
                    i += run;
                    continue;
                }
                _ => {}
            }
        }
        // `**bold**` is read as plain text; `***` is bold italic.
        push(&mut out, c, tilde || span.is_some_and(|s| s.1 != 2), fonts);
        i += 1;
    }
    out
}

fn push(out: &mut String, c: char, in_italics: bool, fonts: &Fonts) {
    match italic(c) {
        Some(i) if in_italics && takes_italics(c) && fonts.italic_differs(c) => out.push(i),
        _ => out.push(c),
    }
}

/// A blank line (only spaces and CRs before the next newline) follows the
/// newline at `i`.
fn blank_line_follows(chars: &[char], i: usize) -> bool {
    chars[i + 1..].iter().take_while(|&&c| c != '\n').all(|&c| c == '\r' || c == ' ' || c == '\t')
        && chars[i + 1..].contains(&'\n')
}

/// A delimiter run at `i` can open a span: text follows it, and for `_`,
/// it doesn't follow a letter or digit (so `snake_case` stays as it is).
fn opens(chars: &[char], i: usize, run: usize) -> bool {
    let next = chars.get(i + run);
    let prev = i.checked_sub(1).map(|p| chars[p]);
    next.is_some_and(|n| !n.is_whitespace()) && !(chars[i] == '_' && prev.is_some_and(char::is_alphanumeric))
}

/// A delimiter run at `i` can close a span: it follows text, and for `_`,
/// no letter or digit follows it.
fn closes(chars: &[char], i: usize, run: usize) -> bool {
    let prev = i.checked_sub(1).map(|p| chars[p]);
    let next = chars.get(i + run);
    prev.is_some_and(|p| !p.is_whitespace()) && !(chars[i] == '_' && next.is_some_and(|n| n.is_alphanumeric()))
}

/// A run that closes the one at `i` comes before the next blank line, so
/// a lone `*` or `_` stays as it is.
fn closer_ahead(chars: &[char], i: usize, run: usize) -> bool {
    let d = chars[i];
    let mut j = i + run;
    while j < chars.len() {
        if chars[j] == '\n' && blank_line_follows(chars, j) {
            return false;
        }
        if chars[j] == '\\' && chars.get(j + 1).is_some_and(|n| n.is_ascii_punctuation()) {
            j += 2;
            continue;
        }
        if chars[j] == d {
            let n = chars[j..].iter().take_while(|&&c| c == d).count();
            if n == run && closes(chars, j, n) {
                return true;
            }
            j += n;
        } else {
            j += 1;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A font where every printable character has a glyph of its own.
    fn font() -> Font {
        let mut f = Font::new("test", 12);
        for (i, g) in f.glyphs.iter_mut().enumerate().skip(0x21).take(0x500) {
            g.width = 5;
            g.rows[4] = (i as u16) | 0x8000;
        }
        f
    }

    /// The text with italic characters shown in `[...]`.
    fn shown(s: &str) -> String {
        let mut out = String::new();
        let mut open = false;
        for c in s.chars() {
            let (c, i) = plain(c);
            if i != open {
                out.push(if i { '[' } else { ']' });
                open = i;
            }
            out.push(c);
        }
        if open {
            out.push(']');
        }
        out
    }

    #[test]
    fn tilde_markup() {
        let f = font();
        let fonts = Fonts { regular: &f, italic: None };
        assert_eq!(shown(&apply("a ~*big~/* dog", false, &fonts)), "a [big] dog");
        assert_eq!(shown(&apply("~*one two~/*", false, &fonts)), "[one] [two]");
        // Ends at a blank line; markup in other codes is left alone.
        assert_eq!(shown(&apply("~*a\n\nb ~b{x_*y.bmp}", true, &fonts)), "[a]\n\nb ~b{x_*y.bmp}");
    }

    #[test]
    fn markdown_markup() {
        let f = font();
        let fonts = Fonts { regular: &f, italic: None };
        let md = |s| shown(&apply(s, true, &fonts));
        assert_eq!(md("He *said* _no_."), "He [said] [no].");
        assert_eq!(md("**bold** and ***both***"), "bold and [both]");
        assert_eq!(md("snake_case_name and 2 * 3 * 4"), "snake_case_name and 2 * 3 * 4");
        assert_eq!(md("a lone * star\n\nand *b*"), "a lone * star\n\nand [b]");
        assert_eq!(md(r"\*not\* *a\*b*"), "*not* [a*b]");
        assert_eq!(shown(&apply("*not markdown*", false, &fonts)), "*not markdown*");
    }

    #[test]
    fn glyphs_from_the_italic_font_or_slanted() {
        let regular = font();
        let mut it = Font::new("italic", 12);
        it.glyphs['a' as usize] = Glyph { width: 6, combining: false, rows: [1; 16] };
        // ',' is the same as the regular one: it stays regular.
        it.glyphs[',' as usize] = regular.glyphs[',' as usize];
        let fonts = Fonts { regular: &regular, italic: Some(&it) };
        assert_eq!(shown(&apply("~*ab,", false, &fonts)), "[ab],");
        assert_eq!(fonts.glyph(italic('a').unwrap()).rows, [1; 16]);
        // 'b' isn't in the italic font: slanted.
        let b = fonts.glyph(italic('b').unwrap());
        assert_eq!(b.width, 6);
        assert_eq!(b.rows[4], regular.glyphs['b' as usize].rows[4] >> 1);
    }
}
