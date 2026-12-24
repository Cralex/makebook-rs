//! How text is laid out: its direction, how lines break, and whether
//! letters join.
//!
//! Makebook 4.92 ties this to the code page chosen when opening a text: for
//! example, Hebrew text is laid out right to left only when read as code
//! page 1255. Here it is a setting of its own, which [`Writing::detect`]
//! can also choose from the text.

use std::fmt;
use std::str::FromStr;

/// A way of laying out text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Writing {
    /// Left to right, broken between words: Latin, Greek, Cyrillic, Thai
    /// and every other script Makebook doesn't treat specially.
    #[default]
    Western,
    /// Right to left (Makebook: code page 1255).
    Hebrew,
    /// Right to left, letters joined (Makebook: code page 1256).
    Arabic,
    /// Broken between any characters, with Makebook's line-break rules for
    /// punctuation; runs of spaces become one ideographic space (932).
    Japanese,
    /// As Japanese; the default indent is two characters (936 and 950).
    Chinese,
    /// As Japanese, but every space is kept (949).
    Korean,
}

impl Writing {
    /// Every writing, in the order listed in help text.
    pub const ALL: [Writing; 6] =
        [Writing::Western, Writing::Hebrew, Writing::Arabic, Writing::Japanese, Writing::Chinese, Writing::Korean];

    /// The writing Makebook uses for text read in a code page.
    pub fn from_code_page(code_page: u16) -> Self {
        match code_page {
            1255 => Writing::Hebrew,
            1256 => Writing::Arabic,
            932 => Writing::Japanese,
            936 | 950 => Writing::Chinese,
            949 => Writing::Korean,
            _ => Writing::Western,
        }
    }

    /// Choose the writing from the letters of a text: the script with the
    /// most letters wins, so a few Hebrew words in an English book don't
    /// turn it right to left. A CJK character counts as two letters, being
    /// closer to a word. Japanese is told from Chinese by its kana.
    pub fn detect(text: &str) -> Self {
        Writing::detect_letters(text).unwrap_or_default()
    }

    /// As [`Writing::detect`], but `None` for a text with no letters.
    pub fn detect_letters(text: &str) -> Option<Self> {
        let (mut western, mut hebrew, mut arabic, mut kana, mut han, mut hangul) = (0usize, 0, 0, 0, 0, 0);
        for c in text.chars() {
            match u32::from(c) {
                0x0590..=0x05FF | 0xFB1D..=0xFB4F => hebrew += 1,
                0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => arabic += 1,
                0x3040..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9F => kana += 1,
                0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x3FFFF => han += 1,
                0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7AF => hangul += 1,
                _ if c.is_alphabetic() => western += 1,
                _ => {}
            }
        }
        let cjk = 2 * (kana + han + hangul);
        let most = western.max(hebrew).max(arabic).max(cjk);
        if most == 0 {
            return None;
        }
        Some(if most == western {
            Writing::Western
        } else if most == hebrew {
            Writing::Hebrew
        } else if most == arabic {
            Writing::Arabic
        } else if hangul >= kana + han {
            Writing::Korean
        } else if kana * 10 >= han {
            // Japanese prose is mostly kana; even dense text has a fifth.
            Writing::Japanese
        } else {
            Writing::Chinese
        })
    }

    /// Lines run right to left.
    pub fn right_to_left(self) -> bool {
        matches!(self, Writing::Hebrew | Writing::Arabic)
    }

    /// Lines break between any characters (Chinese, Japanese and Korean).
    pub fn cjk(self) -> bool {
        matches!(self, Writing::Japanese | Writing::Chinese | Writing::Korean)
    }

    /// Makebook's default paragraph indent (the x of a paragraph's first
    /// line): two full-width characters for Chinese, from the font's
    /// height; otherwise 13.
    pub fn default_indent(self, font_height: u8) -> u8 {
        match self {
            // Makebook's dialog shows 2 × height + 2 and writes it plus 1.
            Writing::Chinese => font_height.saturating_mul(2).saturating_add(3),
            _ => 13,
        }
    }

    /// The name used on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Writing::Western => "western",
            Writing::Hebrew => "hebrew",
            Writing::Arabic => "arabic",
            Writing::Japanese => "japanese",
            Writing::Chinese => "chinese",
            Writing::Korean => "korean",
        }
    }
}

impl fmt::Display for Writing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Writing {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        Writing::ALL.into_iter().find(|w| w.name().eq_ignore_ascii_case(s)).ok_or_else(|| {
            let names: Vec<_> = Writing::ALL.iter().map(|w| w.name()).collect();
            format!("unknown writing {s:?} (one of {})", names.join(", "))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Writing;

    #[test]
    fn detects_the_main_script() {
        assert_eq!(Writing::detect("Chapter 1\n\nIt was a dark night."), Writing::Western);
        assert_eq!(Writing::detect("Он сказал: «Привет»."), Writing::Western);
        assert_eq!(Writing::detect("He said שלום and left the room."), Writing::Western);
        assert_eq!(Writing::detect("פרק א\n\nפסקה ראשונה, with a word."), Writing::Hebrew);
        assert_eq!(Writing::detect("الفصل الأول"), Writing::Arabic);
        assert_eq!(Writing::detect("第一章\n\n吾輩は猫である。名前はまだ無い。"), Writing::Japanese);
        assert_eq!(Writing::detect("第一章\n\n这是第一段。"), Writing::Chinese);
        assert_eq!(Writing::detect("第一章\n\n這是第一段。"), Writing::Chinese);
        assert_eq!(Writing::detect("제1장\n\n첫 번째 단락입니다."), Writing::Korean);
        assert_eq!(Writing::detect(""), Writing::Western);
        assert_eq!(Writing::detect_letters("~c 12. * * *"), Some(Writing::Western)); // 'c'
        assert_eq!(Writing::detect_letters("12. * * *"), None);
        // An English word in a Japanese sentence.
        assert_eq!(Writing::detect("私はiPhoneを使います。"), Writing::Japanese);
    }

    #[test]
    fn names_round_trip() {
        for w in Writing::ALL {
            assert_eq!(w.name().parse::<Writing>(), Ok(w));
        }
        assert!("klingon".parse::<Writing>().is_err());
    }
}
