//! Import bitmap fonts in the BDF format (Glyph Bitmap Distribution Format
//! 2.1), as many free pixel fonts are published, into Makebook fonts.
//!
//! Each glyph is placed on the font's baseline: row 0 is the font's ascent
//! above it. The line height is the ascent plus the descent, or what the
//! caller asks for (extra rows go below, as line spacing).

use crate::font::{Font, Glyph, MAX_SIZE};
use crate::Error;

/// How to import.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The font's name (at most 16 bytes); the BDF's family name and pixel
    /// size if `None`.
    pub name: Option<String>,
    /// The line height, if not the font's ascent plus descent.
    pub height: Option<u8>,
    /// Pixels from the top of the line to the baseline, if not the font's
    /// ascent: less moves glyphs up, for fonts whose ascent leaves empty
    /// rows above them.
    pub ascent: Option<u8>,
}

/// A font imported from BDF, and what couldn't be imported.
pub struct Imported {
    pub font: Font,
    pub glyphs: usize,
    pub warnings: Vec<String>,
}

/// Whether `c` is drawn over the character before it, as Makebook's fonts
/// mark Hebrew points: combining accents, Hebrew points and cantillation,
/// and Arabic vowel marks.
pub fn is_combining(c: u32) -> bool {
    matches!(c,
        0x0300..=0x036F
        | 0x0483..=0x0489
        | 0x0591..=0x05BD
        | 0x05BF
        | 0x05C1..=0x05C2
        | 0x05C4..=0x05C5
        | 0x05C7
        | 0x0610..=0x061A
        | 0x064B..=0x065F
        | 0x0670
        | 0x06D6..=0x06DC
        | 0x06DF..=0x06E4
        | 0x06E7..=0x06E8
        | 0x06EA..=0x06ED
        | 0x0E31
        | 0x0E34..=0x0E3A
        | 0x0E47..=0x0E4E
        | 0x1AB0..=0x1AFF
        | 0x1DC0..=0x1DFF
        | 0x20D0..=0x20FF
        | 0xFE20..=0xFE2F)
}

fn numbers<const N: usize>(rest: &str, what: &str, line: usize) -> Result<[i32; N], Error> {
    let mut out = [0; N];
    let mut it = rest.split_whitespace();
    for o in &mut out {
        *o = it
            .next()
            .and_then(|t| t.parse().ok())
            .ok_or_else(|| Error::Format(format!("line {line}: bad {what}")))?;
    }
    Ok(out)
}

/// One glyph as the BDF gives it.
#[derive(Default)]
struct Char {
    encoding: i64,
    dwidth: i32,
    bbx: [i32; 4],
    rows: Vec<u32>,
}

pub fn import(text: &str, opts: &Options) -> Result<Imported, Error> {
    let mut lines = text.lines().enumerate().map(|(i, l)| (i + 1, l.trim()));
    let (mut ascent, mut descent) = (None, None);
    let mut bbox = None;
    let (mut family, mut pixel_size) = (None, None);
    let mut chars = Vec::new();
    let mut seen_start = false;
    while let Some((n, line)) = lines.next() {
        let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
        match key {
            "STARTFONT" => seen_start = true,
            "FONTBOUNDINGBOX" => bbox = Some(numbers::<4>(rest, "FONTBOUNDINGBOX", n)?),
            "FONT_ASCENT" => ascent = Some(numbers::<1>(rest, "FONT_ASCENT", n)?[0]),
            "FONT_DESCENT" => descent = Some(numbers::<1>(rest, "FONT_DESCENT", n)?[0]),
            "FAMILY_NAME" => family = Some(rest.trim().trim_matches('"').to_owned()),
            "PIXEL_SIZE" => pixel_size = rest.trim().parse::<i32>().ok(),
            "STARTCHAR" => {
                let mut c = Char { encoding: -1, ..Char::default() };
                let mut in_bitmap = false;
                for (n, line) in lines.by_ref() {
                    let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
                    match key {
                        "ENDCHAR" => break,
                        "ENCODING" => c.encoding = rest.split_whitespace().next().and_then(|t| t.parse().ok()).unwrap_or(-1),
                        "DWIDTH" => c.dwidth = numbers::<1>(rest, "DWIDTH", n)?[0],
                        "BBX" => c.bbx = numbers::<4>(rest, "BBX", n)?,
                        "BITMAP" => in_bitmap = true,
                        hex if in_bitmap => {
                            let bits = u32::from_str_radix(hex, 16)
                                .map_err(|_| Error::Format(format!("line {n}: bad bitmap row {hex:?}")))?;
                            // Left-align the row in 32 bits.
                            let shift = 32usize.checked_sub(4 * hex.len()).ok_or_else(|| Error::Format(format!("line {n}: bitmap row too wide")))?;
                            c.rows.push(if shift == 32 { 0 } else { bits << shift });
                        }
                        _ => {}
                    }
                }
                chars.push(c);
            }
            _ => {}
        }
    }
    if !seen_start {
        return Err(Error::Format("not a BDF font (no STARTFONT)".into()));
    }
    let bbox = bbox.unwrap_or([0, 0, 0, 0]);
    let font_ascent = ascent.unwrap_or(bbox[1] + bbox[3]);
    let descent = descent.unwrap_or(-bbox[3]);
    let ascent = opts.ascent.map_or(font_ascent, i32::from);
    let natural = ascent + descent;
    let height = opts.height.map_or(natural, i32::from);
    if !(1..=i32::from(MAX_SIZE)).contains(&height) {
        return Err(Error::Unsupported(format!(
            "line height {height} (ascent {ascent} + descent {descent}); Makebook fonts are at most {MAX_SIZE} pixels"
        )));
    }
    let name = opts.name.clone().unwrap_or_else(|| match (family, pixel_size) {
        (Some(f), Some(p)) => format!("{f} {p}"),
        (Some(f), None) => f,
        _ => "BDF font".into(),
    });
    let name: String = name.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(16).collect();
    let mut font = Font::new(&name, height as u8);
    let (mut wide, mut beyond, mut cut, mut glyphs) = (0, 0, 0, 0);
    // Characters that lost pixels, for the warning.
    let mut cut_chars: Vec<char> = Vec::new();
    for c in &chars {
        let Ok(code) = u16::try_from(c.encoding) else {
            if c.encoding > 0xFFFF {
                beyond += 1;
            }
            continue;
        };
        let [w, h, xo, yo] = c.bbx;
        let combining = is_combining(u32::from(code)) || (c.dwidth == 0 && w > 0);
        // Marks hanging left of the origin are drawn from x = 0.
        let xo = if combining { xo.max(0) } else { xo };
        if c.dwidth > i32::from(MAX_SIZE) || xo + w > i32::from(MAX_SIZE) || xo < 0 {
            wide += 1;
            continue;
        }
        let mut g = Glyph { width: c.dwidth.clamp(0, 127) as u8, combining, rows: [0; 16] };
        let top = ascent - (yo + h);
        for (r, &bits) in c.rows.iter().enumerate().take(h.max(0) as usize) {
            let y = top + r as i32;
            if bits == 0 {
                continue;
            }
            if !(0..height).contains(&y) {
                cut += 1;
                if let Some(ch) = char::from_u32(u32::from(code)) {
                    if cut_chars.last() != Some(&ch) {
                        cut_chars.push(ch);
                    }
                }
                continue;
            }
            // Keep the box's width, placed at its x offset.
            let mask = if w >= 32 { u32::MAX } else { !(u32::MAX >> w) };
            g.rows[y as usize] |= ((bits & mask) >> (16 + xo)) as u16;
        }
        font.glyphs[usize::from(code)] = g;
        glyphs += 1;
    }
    let mut warnings = Vec::new();
    if wide > 0 {
        warnings.push(format!("{wide} glyphs wider than {MAX_SIZE} pixels were left out"));
    }
    if beyond > 0 {
        warnings.push(format!("{beyond} characters beyond U+FFFF were left out (Makebook fonts stop there)"));
    }
    if cut > 0 {
        let shown: String = cut_chars.iter().take(24).collect();
        let more = if cut_chars.len() > 24 { " …" } else { "" };
        warnings.push(format!(
            "{} characters lose pixels outside the {height}-pixel line ({cut} rows): {shown}{more}",
            cut_chars.len()
        ));
    }
    Ok(Imported { font, glyphs, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "STARTFONT 2.1
FONT -test-Tiny-Medium-R-Normal--8-80-75-75-P-50-ISO10646-1
SIZE 8 75 75
FONTBOUNDINGBOX 6 8 0 -2
STARTPROPERTIES 4
FAMILY_NAME \"Tiny\"
PIXEL_SIZE 8
FONT_ASCENT 6
FONT_DESCENT 2
ENDPROPERTIES
CHARS 3
STARTCHAR A
ENCODING 65
SWIDTH 500 0
DWIDTH 5 0
BBX 4 5 0 0
BITMAP
60
90
F0
90
90
ENDCHAR
STARTCHAR g
ENCODING 103
DWIDTH 5 0
BBX 4 5 0 -2
BITMAP
70
90
70
10
60
ENDCHAR
STARTCHAR acute
ENCODING 769
DWIDTH 0 0
BBX 2 2 -3 4
BITMAP
40
80
ENDCHAR
ENDFONT
";

    #[test]
    fn glyphs_stand_on_the_baseline() {
        let imp = import(SAMPLE, &Options::default()).unwrap();
        let f = &imp.font;
        assert_eq!((f.name.as_str(), f.height, imp.glyphs), ("Tiny 8", 8, 3));
        let a = f.glyph('A').unwrap();
        assert_eq!(a.width, 5);
        // Ascent 6: a 5-row glyph at y offset 0 fills rows 1–5.
        assert_eq!(&a.rows[..7], &[0, 0x6000, 0x9000, 0xF000, 0x9000, 0x9000, 0]);
        // A descender reaches the last two rows.
        let g = f.glyph('g').unwrap();
        assert_eq!(&g.rows[3..8], &[0x7000, 0x9000, 0x7000, 0x1000, 0x6000]);
        let acute = f.glyph('\u{301}').unwrap();
        assert!(acute.combining);
        // Drawn from x = 0, though it hangs left of the origin.
        assert_eq!(&acute.rows[..2], &[0x4000, 0x8000]);
        assert!(imp.warnings.is_empty(), "{:?}", imp.warnings);
    }

    #[test]
    fn a_smaller_ascent_moves_glyphs_up() {
        let f = import(SAMPLE, &Options { ascent: Some(5), height: Some(7), ..Options::default() }).unwrap().font;
        assert_eq!(&f.glyph('A').unwrap().rows[..2], &[0x6000, 0x9000]);
        assert_eq!(f.glyph('g').unwrap().rows[6], 0x6000);
    }

    #[test]
    fn extra_height_is_line_spacing() {
        let f = import(SAMPLE, &Options { height: Some(10), ..Options::default() }).unwrap().font;
        assert_eq!(f.height, 10);
        assert_eq!(f.glyph('A').unwrap().rows[1], 0x6000);
    }
}
