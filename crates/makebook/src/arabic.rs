//! Arabic shaping as Makebook 4.92b does it for code page 1256 text.
//!
//! Makebook shapes each word before measuring it: every letter takes its
//! final, initial or medial presentation form (U+FBxx, U+FExx) from its
//! neighbours, skipping vowel marks, and a lam followed by an alef becomes
//! a lam-alef ligature. A letter that joins neither neighbour keeps its
//! base code. Its table covers U+0621–U+06D3; the rows for U+06D2 and
//! U+06D3 run into the ligature table that follows it, so those two
//! letters are never reshaped but count as joining on both sides, and two
//! rows give U+0001 as a form. Both quirks are kept here.

#[derive(Clone, Copy, PartialEq)]
enum Join {
    /// Joins both neighbours: has final, initial and medial forms.
    Dual,
    /// Joins only the letter before it: has a final form.
    Right,
}
use Join::*;

/// `(letter, joining, final, initial, medial)`.
#[rustfmt::skip]
const FORMS: &[(u16, Join, u16, u16, u16)] = &[
    (0x0622, Right, 0xFE82, 0, 0),
    (0x0623, Right, 0xFE84, 0, 0),
    (0x0624, Right, 0xFE86, 0, 0),
    (0x0625, Right, 0xFE88, 0, 0),
    (0x0626, Dual, 0xFE8A, 0xFE8B, 0xFE8C),
    (0x0627, Right, 0xFE8E, 0, 0),
    (0x0628, Dual, 0xFE90, 0xFE91, 0xFE92),
    (0x0629, Right, 0xFE94, 0, 0),
    (0x062A, Dual, 0xFE96, 0xFE97, 0xFE98),
    (0x062B, Dual, 0xFE9A, 0xFE9B, 0xFE9C),
    (0x062C, Dual, 0xFE9E, 0xFE9F, 0xFEA0),
    (0x062D, Dual, 0xFEA2, 0xFEA3, 0xFEA4),
    (0x062E, Dual, 0xFEA6, 0xFEA7, 0xFEA8),
    (0x062F, Right, 0xFEAA, 0, 0),
    (0x0630, Right, 0xFEAC, 0, 0),
    (0x0631, Right, 0xFEAE, 0, 0),
    (0x0632, Right, 0xFEB0, 0, 0),
    (0x0633, Dual, 0xFEB2, 0xFEB3, 0xFEB4),
    (0x0634, Dual, 0xFEB6, 0xFEB7, 0xFEB8),
    (0x0635, Dual, 0xFEBA, 0xFEBB, 0xFEBC),
    (0x0636, Dual, 0xFEBE, 0xFEBF, 0xFEC0),
    (0x0637, Dual, 0xFEC2, 0xFEC3, 0xFEC4),
    (0x0638, Dual, 0xFEC6, 0xFEC7, 0xFEC8),
    (0x0639, Dual, 0xFECA, 0xFECB, 0xFECC),
    (0x063A, Dual, 0xFECE, 0xFECF, 0xFED0),
    (0x0640, Dual, 0x0640, 0x0640, 0x0640),
    (0x0641, Dual, 0xFED2, 0xFED3, 0xFED4),
    (0x0642, Dual, 0xFED6, 0xFED7, 0xFED8),
    (0x0643, Dual, 0xFEDA, 0xFEDB, 0xFEDC),
    (0x0644, Dual, 0xFEDE, 0xFEDF, 0xFEE0),
    (0x0645, Dual, 0xFEE2, 0xFEE3, 0xFEE4),
    (0x0646, Dual, 0xFEE6, 0xFEE7, 0xFEE8),
    (0x0647, Dual, 0xFEEA, 0xFEEB, 0xFEEC),
    (0x0648, Right, 0xFEEE, 0, 0),
    (0x0649, Dual, 0xFEF0, 0xFBE8, 0xFBE9),
    (0x064A, Dual, 0xFEF2, 0xFEF3, 0xFEF4),
    (0x0671, Right, 0xFB51, 0, 0),
    (0x0677, Right, 0x0001, 0, 0),
    (0x0679, Dual, 0xFB67, 0xFB68, 0xFB69),
    (0x067A, Dual, 0xFB5F, 0xFB60, 0xFB61),
    (0x067B, Dual, 0xFB53, 0xFB54, 0xFB55),
    (0x067E, Dual, 0xFB57, 0xFB58, 0xFB59),
    (0x067F, Dual, 0xFB63, 0xFB64, 0xFB65),
    (0x0680, Dual, 0xFB5B, 0xFB5C, 0xFB5D),
    (0x0683, Dual, 0xFB77, 0xFB78, 0xFB79),
    (0x0684, Dual, 0xFB73, 0xFB74, 0xFB75),
    (0x0686, Dual, 0xFB7B, 0xFB7C, 0xFB7D),
    (0x0687, Dual, 0xFB7F, 0xFB80, 0xFB81),
    (0x0688, Right, 0xFB89, 0, 0),
    (0x068C, Right, 0xFB85, 0, 0),
    (0x068D, Right, 0xFB83, 0, 0),
    (0x068E, Right, 0xFB87, 0, 0),
    (0x0691, Right, 0xFB8D, 0, 0),
    (0x0698, Right, 0xFB8B, 0, 0),
    (0x06A4, Dual, 0xFB6B, 0xFB6C, 0xFB6D),
    (0x06A6, Dual, 0xFB6F, 0xFB70, 0xFB71),
    (0x06A9, Dual, 0xFB8F, 0xFB90, 0xFB91),
    (0x06AD, Dual, 0xFBD4, 0xFBD5, 0xFBD6),
    (0x06AF, Dual, 0xFB93, 0xFB94, 0xFB95),
    (0x06B0, Dual, 0xFB9B, 0xFB9C, 0xFB9D),
    (0x06B1, Dual, 0xFB97, 0xFB98, 0xFB99),
    (0x06B8, Dual, 0xFB9F, 0x0001, 0x0001),
    (0x06B9, Dual, 0xFBA1, 0xFBA2, 0xFBA3),
    (0x06BC, Dual, 0xFBAB, 0xFBAC, 0xFBAD),
    (0x06BE, Right, 0xFBA5, 0, 0),
    (0x06BF, Dual, 0xFBA7, 0xFBA8, 0xFBA9),
    (0x06C3, Right, 0xFBE1, 0, 0),
    (0x06C4, Right, 0xFBDA, 0, 0),
    (0x06C5, Right, 0xFBD8, 0, 0),
    (0x06C6, Right, 0xFBDC, 0, 0),
    (0x06C7, Right, 0xFBE3, 0, 0),
    (0x06C9, Right, 0xFBDF, 0, 0),
    (0x06CA, Dual, 0xFBFD, 0xFBFE, 0xFBFF),
    (0x06CE, Dual, 0xFBE5, 0xFBE6, 0xFBE7),
    (0x06D0, Right, 0xFBAF, 0, 0),
    (0x06D1, Right, 0xFBB1, 0, 0),
];

/// Lam (initial, then medial) and alef (final) forms, and the ligature
/// that replaces them.
const LIGATURES: [(u16, u16, u16); 8] = [
    (0xFEE0, 0xFE82, 0xFEF6),
    (0xFEE0, 0xFE84, 0xFEF8),
    (0xFEE0, 0xFE88, 0xFEFA),
    (0xFEE0, 0xFE8E, 0xFEFC),
    (0xFEDF, 0xFE82, 0xFEF5),
    (0xFEDF, 0xFE84, 0xFEF7),
    (0xFEDF, 0xFE88, 0xFEF9),
    (0xFEDF, 0xFE8E, 0xFEFB),
];

fn forms(c: char) -> Option<(Join, u16, u16, u16)> {
    let c = u16::try_from(u32::from(c)).ok()?;
    FORMS.binary_search_by_key(&c, |f| f.0).ok().map(|i| (FORMS[i].1, FORMS[i].2, FORMS[i].3, FORMS[i].4))
}

/// A vowel mark (U+064B–U+0655), skipped when finding a letter's
/// neighbours.
fn transparent(c: char) -> bool {
    ('\u{064B}'..='\u{0655}').contains(&c)
}

/// Whether `c` joins the letter after it.
fn joins_next(c: char) -> bool {
    matches!(forms(c), Some((Dual, ..))) || matches!(c, '\u{06D2}' | '\u{06D3}')
}

/// Whether `c` joins the letter before it.
fn joins_prev(c: char) -> bool {
    forms(c).is_some() || matches!(c, '\u{06D2}' | '\u{06D3}')
}

fn ch(code: u16) -> char {
    char::from_u32(code.into()).unwrap_or('\u{FFFD}')
}

/// Shape one word (characters between spaces and codes).
pub fn shape(word: &[char]) -> Vec<char> {
    let n = word.len();
    let mut shaped = Vec::with_capacity(n);
    for i in 0..n {
        let c = word[i];
        let prev = word[..i].iter().rev().find(|&&p| !transparent(p)).copied().unwrap_or(' ');
        let next = word[i + 1..].iter().find(|&&p| !transparent(p)).copied().unwrap_or(' ');
        let (p, q) = (joins_next(prev), joins_prev(next));
        shaped.push(match forms(c) {
            Some((Dual, fin, ini, med)) => match (p, q) {
                (true, true) => ch(med),
                (true, false) => ch(fin),
                (false, true) => ch(ini),
                (false, false) => c,
            },
            Some((Right, fin, ..)) if p => ch(fin),
            _ => c,
        });
    }
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        let c = shaped[i];
        out.push(c);
        i += 1;
        let lam = u32::from(c);
        if !LIGATURES.iter().any(|l| u32::from(l.0) == lam) {
            continue;
        }
        let Some(k) = (i..n).find(|&k| !transparent(shaped[k])) else { continue };
        if let Some(l) = LIGATURES.iter().find(|l| u32::from(l.0) == lam && u32::from(l.1) == u32::from(shaped[k])) {
            *out.last_mut().unwrap() = ch(l.2);
            out.extend_from_slice(&shaped[i..k]);
            i = k + 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(t: &str) -> String {
        shape(&t.chars().collect::<Vec<_>>()).into_iter().collect()
    }

    #[test]
    fn shapes_words() {
        // الأول: alef, lam-alef with hamza, then waw and lam unjoined.
        assert_eq!(s("الأول"), "\u{0627}\u{FEF7}\u{0648}\u{0644}");
        // كتاب: initial, medial, final alef, isolated beh.
        assert_eq!(s("كتاب"), "\u{FEDB}\u{FE98}\u{FE8E}\u{0628}");
        // تُكسر: the damma doesn't break the join.
        assert_eq!(s("تُكسر"), "\u{FE97}\u{064F}\u{FEDC}\u{FEB4}\u{FEAE}");
        // علا: medial lam and final alef become the final ligature.
        assert_eq!(s("علا"), "\u{FECB}\u{FEFC}");
        // على plus a letter: Makebook's medial alef maksura (no glyph).
        assert_eq!(s("علىا"), "\u{FECB}\u{FEE0}\u{FBE9}\u{FE8E}");
    }
}
