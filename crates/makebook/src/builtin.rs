//! Fonts that come with makebook, so books can be made without any of
//! Makebook's files. They are free fonts converted to `.gbf` and stored
//! compressed (zlib) in `crates/makebook/fonts/`; see the README there for
//! their sources, licences and how they were made.

use crate::font::Font;

/// A built-in font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Builtin {
    /// The name to give for `--font` and the like.
    pub name: &'static str,
    pub about: &'static str,
    data: &'static [u8],
}

pub const ARK_PIXEL_10: Builtin = Builtin {
    name: "ark-pixel-10",
    about: "Ark Pixel 10px, proportional: Latin, Greek, Cyrillic and kana, 14-pixel lines (the default)",
    data: include_bytes!("../fonts/ark-pixel-10.gbf.z"),
};

pub const ARK_PIXEL_12: Builtin = Builtin {
    name: "ark-pixel-12",
    about: "Ark Pixel 12px, proportional: larger, with most Chinese characters, 16-pixel lines",
    data: include_bytes!("../fonts/ark-pixel-12.gbf.z"),
};

pub const UNIFONT: Builtin = Builtin {
    name: "unifont",
    about: "GNU Unifont: almost every script, 16-pixel lines (used for characters the font lacks)",
    data: include_bytes!("../fonts/unifont.gbf.z"),
};

pub const ALL: [Builtin; 3] = [ARK_PIXEL_10, ARK_PIXEL_12, UNIFONT];

impl Builtin {
    pub fn by_name(name: &str) -> Option<Builtin> {
        ALL.into_iter().find(|b| b.name.eq_ignore_ascii_case(name))
    }

    pub fn font(&self) -> Font {
        let gbf = miniz_oxide::inflate::decompress_to_vec_zlib(self.data).expect("built-in fonts are valid zlib");
        Font::parse(&gbf).expect("built-in fonts are valid .gbf")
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
        // Chinese comes from Unifont, all in one style, in the default.
        assert!(ARK_PIXEL_10.font().glyph('中').is_some_and(|g| g.rows == [0; 16]));
        assert!(UNIFONT.font().glyph('א').is_some_and(|g| g.rows != [0; 16]));
    }
}
