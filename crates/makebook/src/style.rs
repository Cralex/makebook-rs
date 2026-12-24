//! Italic and bold text, which Makebook doesn't have.
//!
//! The reader draws whatever glyph the book's table holds for each glyph
//! number, so an italic or bold letter is a glyph of its own. Markup is
//! applied to the text before layout: each styled character becomes a code
//! of its own in a private-use plane no text or Makebook font uses (U+F0000
//! and up, a quarter of the plane per style). Layout then measures and
//! numbers it like any other character.
//!
//! An italic glyph comes from the italic font, or failing that is the
//! regular glyph slanted. A bold glyph comes from the bold font, or is the
//! glyph thickened; bold italic is the italic glyph thickened. A character
//! that looks the same styled (such as italic punctuation) stays as it is,
//! so it costs no glyph.
//!
//! Markup: `~*` … `~/*` is italic and `~**` … `~/**` bold. With Markdown
//! on, `*text*` and `_text_` are italic, `**text**` and `__text__` bold and
//! `***text***` both, and a backslash before punctuation makes it literal.
//! Styles end at a blank line whatever the markup.

use crate::font::{Font, Glyph};
use crate::Typesetting;

/// A style of text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub italic: bool,
    pub bold: bool,
}

/// Where styled codes start.
const BASE: u32 = 0xF0000;
/// Characters below this can be styled: each style has this many codes.
const STYLED: u32 = 0x4000;

impl Style {
    const PLAIN: Style = Style { italic: false, bold: false };

    /// The style's quarter of the plane, 1–3 (0 is plain).
    fn index(self) -> u32 {
        u32::from(self.italic) | u32::from(self.bold) << 1
    }
}

/// The code for a character in a style, if it can be styled.
pub fn styled(c: char, style: Style) -> Option<char> {
    let c = u32::from(c);
    match style.index() {
        0 => char::from_u32(c),
        n if c < STYLED => char::from_u32(BASE + (n - 1) * STYLED + c),
        _ => None,
    }
}

/// A character without its style, and the style.
pub fn plain(c: char) -> (char, Style) {
    match u32::from(c).checked_sub(BASE) {
        Some(p) if p < 3 * STYLED => {
            let n = p / STYLED + 1;
            let style = Style { italic: n & 1 != 0, bold: n & 2 != 0 };
            (char::from_u32(p % STYLED).unwrap_or(c), style)
        }
        _ => (c, Style::PLAIN),
    }
}

/// Characters that take styles: letters, digits and punctuation of the
/// scripts they are used with (Latin, Greek, Cyrillic, general
/// punctuation). Spaces, and Hebrew, Arabic and CJK, stay as they are.
fn takes_style(c: char) -> bool {
    !c.is_whitespace()
        && !c.is_control()
        && matches!(u32::from(c), 0x21..=0x058F | 0x1D00..=0x1FFF | 0x2010..=0x205E | 0x20A0..=0x20CF | 0x2100..=0x214F)
}

/// The fonts a book is drawn with: the regular font, fallbacks for
/// characters it lacks, and style fonts.
#[derive(Clone, Copy)]
pub struct Fonts<'a> {
    pub regular: &'a Font,
    pub fallbacks: &'a [Font],
    pub italic: Option<&'a Font>,
    pub bold: Option<&'a Font>,
}

impl<'a> Fonts<'a> {
    pub fn new(regular: &'a Font, t: &'a Typesetting) -> Self {
        Fonts { regular, fallbacks: &t.fallback_fonts, italic: t.italic_font.as_ref(), bold: t.bold_font.as_ref() }
    }

    /// The unstyled glyph for a character: from the regular font, or the
    /// first fallback that has it. `None` if no font has it.
    ///
    /// A fallback font's glyph is moved up or down to stand on the regular
    /// font's baseline. The reader draws only the book font's height in
    /// rows, so a taller fallback can still lose rows: see `cut_off`.
    pub fn base_glyph(&self, c: char) -> Option<Glyph> {
        self.find(c).map(|(g, _)| g)
    }

    /// Whether a fallback glyph for `c` loses pixels: rows that end up above
    /// the line or past the book font's height.
    pub fn cut_off(&self, c: char) -> bool {
        self.find(c).is_some_and(|(g, lost)| lost || g.rows[usize::from(self.regular.height).min(16)..].iter().any(|&r| r != 0))
    }

    /// The base glyph, and whether aligning it lost rows.
    fn find(&self, c: char) -> Option<(Glyph, bool)> {
        let usable = |f: &Font| f.glyph(c).filter(|g| drawn(c, g)).copied();
        if let Some(g) = usable(self.regular) {
            return Some((g, false));
        }
        let fallback = self.fallbacks.iter().find_map(|f| usable(f).map(|g| (f, g)))?;
        let (f, g) = fallback;
        let shift = match (baseline(self.regular), baseline(f)) {
            (Some(to), Some(from)) => i32::from(to) - i32::from(from),
            _ => 0,
        };
        Some(shift_rows(&g, shift))
    }

    /// The glyph a layout character is drawn with.
    pub fn glyph(&self, c: char) -> Glyph {
        let (c, style) = plain(c);
        let from = |font: Option<&Font>| font.and_then(|f| f.glyph(c)).filter(|g| drawn(c, g)).copied();
        let regular = self.base_glyph(c).or_else(|| self.regular.glyph(c).copied()).unwrap_or_default();
        match (style.italic, style.bold) {
            (false, false) => regular,
            (true, false) => from(self.italic).unwrap_or_else(|| slant(&regular, self.regular.height)),
            (false, true) => from(self.bold).unwrap_or_else(|| thicken(&regular)),
            (true, true) => thicken(&from(self.italic).unwrap_or_else(|| slant(&regular, self.regular.height))),
        }
    }

    /// Whether `c` looks different in `style`.
    fn differs(&self, c: char, style: Style) -> bool {
        styled(c, style).is_some_and(|s| self.glyph(s) != self.glyph(c))
    }
}

/// Whether a font draws `c` with `g`: it has pixels, or `c` is a space.
/// (Makebook's fonts fill characters they lack with blank glyphs of some
/// width: Font_12 has no Arabic, only 4-pixel blanks.)
fn drawn(c: char, g: &Glyph) -> bool {
    c.is_whitespace() || g.rows.iter().any(|&r| r != 0)
}

/// The row a font's letters stand on: the bottom row most of its capitals
/// and digits reach. `None` if it draws none of them.
pub fn baseline(font: &Font) -> Option<u8> {
    let mut count = [0u32; 16];
    for c in ('A'..='Z').chain('0'..='9') {
        if let Some(bottom) = font.glyph(c).and_then(|g| g.rows.iter().rposition(|&r| r != 0)) {
            count[bottom] += 1;
        }
    }
    let (row, &n) = count.iter().enumerate().max_by_key(|&(row, &n)| (n, std::cmp::Reverse(row)))?;
    (n > 0).then_some(row as u8)
}

/// The glyph moved `shift` rows down (up if negative), and whether rows
/// with pixels fell off the 16.
fn shift_rows(g: &Glyph, shift: i32) -> (Glyph, bool) {
    let mut out = *g;
    out.rows = [0; 16];
    let mut lost = false;
    for (y, &row) in g.rows.iter().enumerate() {
        match usize::try_from(y as i32 + shift) {
            Ok(to) if to < 16 => out.rows[to] = row,
            _ => lost |= row != 0,
        }
    }
    (out, lost)
}

/// A glyph with no width and no pixels.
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

/// The glyph thickened: every pixel doubled to the right, and the advance
/// one wider.
pub fn thicken(g: &Glyph) -> Glyph {
    if is_missing(g) || g.combining {
        return *g;
    }
    let mut out = *g;
    for row in &mut out.rows {
        *row |= *row >> 1;
    }
    out.width = g.width.saturating_add(1);
    out
}

/// Apply style markup: return the text with the markup removed and each
/// styled character replaced by its code. Markup inside other tilde codes
/// (such as a picture's file name) is left alone.
pub(crate) fn apply(text: &str, markdown: bool, fonts: &Fonts) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut tilde = Style::PLAIN;
    // Open Markdown spans: delimiter and run length (1 italic, 2 bold,
    // 3 both), innermost last.
    let mut spans: Vec<(char, usize)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let style = Style {
            italic: tilde.italic || spans.iter().any(|s| s.1 != 2),
            bold: tilde.bold || spans.iter().any(|s| s.1 >= 2),
        };
        let c = chars[i];
        if c == '\n' && blank_line_follows(&chars, i) {
            (tilde, spans) = (Style::PLAIN, Vec::new());
        }
        if c == '~' {
            if let Some(end) = crate::gba::build::tag_end(&chars, i) {
                out.extend(&chars[i..end]);
                i = end;
                continue;
            }
            let at = |s: &str| chars[i + 1..].starts_with(&s.chars().collect::<Vec<_>>());
            let (code, len, on) = if at("**") {
                ("b", 3, true)
            } else if at("/**") {
                ("b", 4, false)
            } else if at("*") {
                ("i", 2, true)
            } else if at("/*") {
                ("i", 3, false)
            } else {
                ("", 0, false)
            };
            if len > 0 {
                if code == "b" { tilde.bold = on } else { tilde.italic = on }
                i += len;
                continue;
            }
        }
        if markdown && c == '\\' && chars.get(i + 1).is_some_and(|n| n.is_ascii_punctuation()) {
            push(&mut out, chars[i + 1], style, fonts);
            i += 2;
            continue;
        }
        if markdown && (c == '*' || c == '_') {
            let run = chars[i..].iter().take_while(|&&d| d == c).count();
            if spans.last().is_some_and(|&(d, n)| d == c && n == run) && closes(&chars, i, run) {
                spans.pop();
                i += run;
                continue;
            }
            if run <= 3 && opens(&chars, i, run) && closer_ahead(&chars, i, run) {
                spans.push((c, run));
                i += run;
                continue;
            }
        }
        push(&mut out, c, style, fonts);
        i += 1;
    }
    out
}

fn push(out: &mut String, c: char, style: Style, fonts: &Fonts) {
    match styled(c, style) {
        Some(s) if style != Style::PLAIN && takes_style(c) && fonts.differs(c, style) => out.push(s),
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

    /// The text with styled characters marked: `[italic]`, `{bold}`,
    /// `<both>`.
    fn shown(s: &str) -> String {
        let mut out = String::new();
        let mut open = Style::PLAIN;
        let close = |out: &mut String, st: Style| match (st.italic, st.bold) {
            (true, false) => out.push(']'),
            (false, true) => out.push('}'),
            (true, true) => out.push('>'),
            _ => {}
        };
        for c in s.chars() {
            let (c, st) = plain(c);
            if st != open {
                close(&mut out, open);
                match (st.italic, st.bold) {
                    (true, false) => out.push('['),
                    (false, true) => out.push('{'),
                    (true, true) => out.push('<'),
                    _ => {}
                }
                open = st;
            }
            out.push(c);
        }
        close(&mut out, open);
        out
    }

    #[test]
    fn codes_round_trip() {
        for style in [Style::PLAIN, Style { italic: true, bold: false }, Style { italic: false, bold: true }, Style { italic: true, bold: true }] {
            for c in ['a', 'é', 'Ж', '\u{3FFF}'] {
                assert_eq!(plain(styled(c, style).unwrap()), (c, style));
            }
        }
        assert_eq!(styled('中', Style { italic: true, bold: false }), None);
    }

    #[test]
    fn tilde_markup() {
        let f = font();
        let fonts = Fonts { regular: &f, fallbacks: &[], italic: None, bold: None };
        let t = |s| shown(&apply(s, false, &fonts));
        assert_eq!(t("a ~*big~/* dog"), "a [big] dog");
        assert_eq!(t("~*one two~/*"), "[one] [two]");
        assert_eq!(t("~**bold~/** ~*~**both~/**~/*"), "{bold} <both>");
        // Ends at a blank line; markup in other codes is left alone.
        assert_eq!(shown(&apply("~*a\n\nb ~b{x_*y.bmp}", true, &fonts)), "[a]\n\nb ~b{x_*y.bmp}");
    }

    #[test]
    fn markdown_markup() {
        let f = font();
        let fonts = Fonts { regular: &f, fallbacks: &[], italic: None, bold: None };
        let md = |s| shown(&apply(s, true, &fonts));
        assert_eq!(md("He *said* _no_."), "He [said] [no].");
        assert_eq!(md("**bold**, __bold__ and ***both***"), "{bold}, {bold} and <both>");
        assert_eq!(md("*a **b** c*"), "[a] <b> [c]");
        assert_eq!(md("snake_case_name and 2 * 3 * 4"), "snake_case_name and 2 * 3 * 4");
        assert_eq!(md("a lone * star\n\nand *b*"), "a lone * star\n\nand [b]");
        assert_eq!(md(r"\*not\* *a\*b*"), "*not* [a*b]");
        assert_eq!(shown(&apply("*not markdown*", false, &fonts)), "*not markdown*");
    }

    #[test]
    fn glyphs_from_style_fonts_or_made() {
        let regular = font();
        let mut it = Font::new("italic", 12);
        it.glyphs['a' as usize] = Glyph { width: 6, combining: false, rows: [1; 16] };
        // ',' is the same as the regular one: it stays regular.
        it.glyphs[',' as usize] = regular.glyphs[',' as usize];
        let fonts = Fonts { regular: &regular, fallbacks: &[], italic: Some(&it), bold: None };
        assert_eq!(shown(&apply("~*ab,", false, &fonts)), "[ab],");
        let italic = Style { italic: true, bold: false };
        assert_eq!(fonts.glyph(styled('a', italic).unwrap()).rows, [1; 16]);
        // 'b' isn't in the italic font: slanted.
        let b = fonts.glyph(styled('b', italic).unwrap());
        assert_eq!(b.width, 6);
        assert_eq!(b.rows[4], regular.glyphs['b' as usize].rows[4] >> 1);
        // Bold is thickened, bold italic the italic glyph thickened.
        let r = regular.glyphs['b' as usize].rows[4];
        assert_eq!(fonts.glyph(styled('b', Style { italic: false, bold: true }).unwrap()).rows[4], r | r >> 1);
        let both = fonts.glyph(styled('a', Style { italic: true, bold: true }).unwrap());
        assert_eq!((both.width, both.rows[0]), (7, 1));
    }

    #[test]
    fn fallback_fonts_fill_blank_glyphs() {
        let mut regular = Font::new("regular", 12);
        regular.glyphs['a' as usize] = Glyph { width: 5, combining: false, rows: [1; 16] };
        // A blank placeholder with a width, as Makebook's fonts have.
        regular.glyphs['b' as usize].width = 4;
        let mut extra = Font::new("extra", 12);
        extra.glyphs['a' as usize] = Glyph { width: 9, combining: false, rows: [2; 16] };
        extra.glyphs['b' as usize] = Glyph { width: 6, combining: false, rows: [3; 16] };
        let fallbacks = [extra];
        let fonts = Fonts { regular: &regular, fallbacks: &fallbacks, italic: None, bold: None };
        assert_eq!(fonts.glyph('a').width, 5);
        assert_eq!(fonts.glyph('b').width, 6);
        assert_eq!(fonts.base_glyph('c'), None);
        // A space is drawn blank: it isn't missing.
        regular.glyphs[' ' as usize].width = 3;
        let fonts = Fonts { regular: &regular, fallbacks: &[], italic: None, bold: None };
        assert_eq!(fonts.base_glyph(' ').map(|g| g.width), Some(3));
    }

    #[test]
    fn fallback_glyphs_stand_on_the_baseline() {
        // Capitals end on row 9 in the book's font and row 12 in the
        // fallback, as in Font_12 and Font_16.
        let letter = |bottom: usize| {
            let mut g = Glyph { width: 5, ..Default::default() };
            g.rows[bottom] = 1;
            g
        };
        let mut regular = Font::new("regular", 12);
        let mut tall = Font::new("tall", 16);
        for c in ['A', 'B', '1'] {
            regular.glyphs[c as usize] = letter(9);
            tall.glyphs[c as usize] = letter(12);
        }
        tall.glyphs['Q' as usize] = letter(15);
        assert_eq!((baseline(&regular), baseline(&tall)), (Some(9), Some(12)));
        let mut g = letter(12);
        g.rows[5] = 1;
        tall.glyphs['x' as usize] = g;
        let mut g = letter(15);
        g.rows[1] = 1;
        tall.glyphs['y' as usize] = g;
        let fallbacks = [tall];
        let fonts = Fonts { regular: &regular, fallbacks: &fallbacks, italic: None, bold: None };
        let rows = |c| fonts.glyph(c).rows.iter().enumerate().filter(|&(_, &r)| r != 0).map(|(y, _)| y).collect::<Vec<_>>();
        assert_eq!(rows('x'), [2, 9]);
        assert!(!fonts.cut_off('x'));
        // Row 1 goes above the line and row 15 below the font's 12 rows.
        assert_eq!(rows('y'), [12]);
        assert!(fonts.cut_off('y'));
        assert!(!fonts.cut_off('A'));
    }
}
