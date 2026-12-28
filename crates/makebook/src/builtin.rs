//! Fonts that come with makebook, so books can be made without any of
//! Makebook's files. Most are free fonts converted to `.gbf` and stored
//! compressed (zlib) in `crates/makebook/fonts/`; Pocket 8, drawn for
//! makebook, is kept as its text art (see [`crate::art`]). The README there
//! gives their sources, licences and how they were made.

use crate::font::Font;
use crate::Writing;

/// A built-in font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Builtin {
    /// The name to give for `--font` and the like.
    pub name: &'static str,
    pub about: &'static str,
    data: Data,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Data {
    /// A `.gbf`, compressed with zlib.
    Gbf(&'static [u8]),
    /// Text art, as `makebook font import` reads it.
    Art(&'static str),
}

pub const POCKET_8: Builtin = Builtin {
    name: "pocket-8",
    about: "Pocket 8, proportional: Western European, 8-pixel lines (the default for GB books in Western European text)",
    data: Data::Art(include_str!("../fonts/pocket-8.txt")),
};

pub const ARK_PIXEL_10: Builtin = Builtin {
    name: "ark-pixel-10",
    about: "Ark Pixel 10px, proportional: Latin, Greek, Cyrillic and kana, 14-pixel lines (the default)",
    data: Data::Gbf(include_bytes!("../fonts/ark-pixel-10.gbf.z")),
};

pub const ARK_PIXEL_12: Builtin = Builtin {
    name: "ark-pixel-12",
    about: "Ark Pixel 12px, proportional: larger, with most Chinese characters, 16-pixel lines",
    data: Data::Gbf(include_bytes!("../fonts/ark-pixel-12.gbf.z")),
};

pub const UNIFONT: Builtin = Builtin {
    name: "unifont",
    about: "GNU Unifont: almost every script, 16-pixel lines (used for characters the font lacks)",
    data: Data::Gbf(include_bytes!("../fonts/unifont.gbf.z")),
};

pub const ALL: [Builtin; 4] = [ARK_PIXEL_10, ARK_PIXEL_12, POCKET_8, UNIFONT];

/// The font a book is made in when none is given: for a GB book, Pocket 8
/// when it draws every letter of `text`; otherwise Ark Pixel 10px, or
/// Unifont for text mostly in Chinese, Japanese or Korean. Unifont is the
/// fallback for whatever the font lacks.
pub fn default_font(text: &str, writing: Writing, gb: bool) -> Builtin {
    if gb {
        let pocket = POCKET_8.font();
        let draws = |c: char| pocket.glyph(c).is_some_and(|g| g.rows.iter().any(|&r| r != 0));
        if text.chars().all(|c| !c.is_alphabetic() || draws(c)) {
            return POCKET_8;
        }
    }
    match writing {
        Writing::Chinese | Writing::Japanese | Writing::Korean => UNIFONT,
        _ => ARK_PIXEL_10,
    }
}

impl Builtin {
    #[cfg(test)]
    fn import(&self) -> crate::bdf::Imported {
        let Data::Art(text) = self.data else { panic!("{} is not text art", self.name) };
        crate::art::import(text, None).unwrap()
    }

    pub fn by_name(name: &str) -> Option<Builtin> {
        ALL.into_iter().find(|b| b.name.eq_ignore_ascii_case(name))
    }

    pub fn font(&self) -> Font {
        match self.data {
            Data::Gbf(z) => {
                let gbf = miniz_oxide::inflate::decompress_to_vec_zlib(z).expect("built-in fonts are valid zlib");
                Font::parse(&gbf).expect("built-in fonts are valid .gbf")
            }
            Data::Art(text) => crate::art::import(text, None).expect("built-in text art is valid").font,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_builtin_font_loads() {
        for b in ALL {
            let f = b.font();
            assert!(f.glyph('A').is_some_and(|g| g.width > 0), "{}", b.name);
        }
        assert_eq!(ARK_PIXEL_10.font().height, 14);
        assert_eq!(ARK_PIXEL_12.font().height, 16);
        assert_eq!(UNIFONT.font().height, 16);
        assert_eq!(POCKET_8.font().height, 8);
        // Chinese comes from Unifont, all in one style, in the default.
        assert!(ARK_PIXEL_10.font().glyph('中').is_some_and(|g| g.rows == [0; 16]));
        assert!(UNIFONT.font().glyph('א').is_some_and(|g| g.rows != [0; 16]));
    }

    #[test]
    fn gb_books_are_in_pocket_8_when_it_has_their_letters() {
        assert_eq!(default_font("Señor Muñoz, “Œuvre” — 10 €", Writing::Western, true), POCKET_8);
        assert_eq!(default_font("Señor Muñoz", Writing::Western, false), ARK_PIXEL_10);
        assert_eq!(default_font("Привет, мир", Writing::Western, true), ARK_PIXEL_10);
        assert_eq!(default_font("Łódź", Writing::Western, true), ARK_PIXEL_10);
        assert_eq!(default_font("中文", Writing::Chinese, true), UNIFONT);
        // Signs it lacks come from Unifont, and don't decide the font.
        assert_eq!(default_font("Café ♥ ☺", Writing::Western, true), POCKET_8);
    }

    #[test]
    fn pocket_8_has_every_western_character() {
        let font = POCKET_8.import();
        assert!(font.warnings.is_empty(), "{:?}", font.warnings);
        let font = font.font;
        // ASCII, Latin-1 and the letters and signs Windows-1252 adds.
        let extra = "€‚ƒ„…†‡ˆ‰Š‹ŒŽ‘’“”•–—˜™š›œžŸ";
        for c in (' '..='~').chain('\u{a0}'..='ÿ').chain(extra.chars()) {
            let g = font.glyph(c).unwrap_or_else(|| panic!("{c:?} missing"));
            assert!(g.width > 0, "{c:?}");
            let inked = g.rows.iter().any(|&r| r != 0);
            assert_eq!(inked, !matches!(c, ' ' | '\u{a0}'), "{c:?}");
        }
    }
}
