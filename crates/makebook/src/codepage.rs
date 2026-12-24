//! Text encodings for source files.
//!
//! Makebook 4.92 reads text in a Windows code page and looks glyphs up by
//! Unicode. [`decode`] reads a text as Makebook does; [`decode_auto`]
//! works out the encoding itself. Bytes the code page leaves undefined all map to U+0000, which
//! fonts draw as a "missing character" box.

/// Windows-1252 bytes 0x80–0x9F (the rest is Latin-1). `None` = undefined.
const CP1252_HIGH: [Option<char>; 32] = [
    Some('\u{20AC}'), None, Some('\u{201A}'), Some('\u{0192}'),
    Some('\u{201E}'), Some('\u{2026}'), Some('\u{2020}'), Some('\u{2021}'),
    Some('\u{02C6}'), Some('\u{2030}'), Some('\u{0160}'), Some('\u{2039}'),
    Some('\u{0152}'), None, Some('\u{017D}'), None,
    None, Some('\u{2018}'), Some('\u{2019}'), Some('\u{201C}'),
    Some('\u{201D}'), Some('\u{2022}'), Some('\u{2013}'), Some('\u{2014}'),
    Some('\u{02DC}'), Some('\u{2122}'), Some('\u{0161}'), Some('\u{203A}'),
    Some('\u{0153}'), None, Some('\u{017E}'), Some('\u{0178}'),
];

/// Decode Windows-1252 text. Undefined bytes become U+0000.
pub fn decode_cp1252(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| match b {
            0x80..=0x9F => CP1252_HIGH[usize::from(b - 0x80)].unwrap_or('\0'),
            _ => char::from(b),
        })
        .collect()
}

/// Encode text in Windows-1252; characters it lacks become `?`.
pub fn encode_cp1252(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| match u32::from(c) {
            0..=0x7F | 0xA0..=0xFF => c as u8,
            _ => CP1252_HIGH.iter().position(|&h| h == Some(c)).map_or(b'?', |i| 0x80 + i as u8),
        })
        .collect()
}

/// Decode source text: UTF-8 if it has a byte-order mark or is valid UTF-8
/// with non-ASCII characters, otherwise Windows-1252 (Makebook's default).
pub fn decode_source(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        return String::from_utf8_lossy(rest).into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => decode_cp1252(bytes),
    }
}

/// How [`decode_auto`] read a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detected {
    /// UTF-8 or UTF-16: marked by a byte-order mark, or valid UTF-8.
    Unicode(&'static str),
    /// Guessed to be in this Windows code page, one Makebook offers, and
    /// read with Makebook's table for it.
    CodePage(u16),
    /// Guessed to be in another legacy encoding (such as EUC-JP or KOI8-R),
    /// which Makebook can't read.
    Other(&'static str),
}

impl std::fmt::Display for Detected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Detected::Unicode(name) | Detected::Other(name) => f.write_str(name),
            Detected::CodePage(cp) => write!(f, "code page {cp}"),
        }
    }
}

/// The Windows code pages Makebook offers, by encoding_rs encoding.
const CODE_PAGES: [(u16, &encoding_rs::Encoding); 14] = [
    (874, encoding_rs::WINDOWS_874),
    (932, encoding_rs::SHIFT_JIS),
    (936, encoding_rs::GBK),
    (949, encoding_rs::EUC_KR),
    (950, encoding_rs::BIG5),
    (1250, encoding_rs::WINDOWS_1250),
    (1251, encoding_rs::WINDOWS_1251),
    (1252, encoding_rs::WINDOWS_1252),
    (1253, encoding_rs::WINDOWS_1253),
    (1254, encoding_rs::WINDOWS_1254),
    (1255, encoding_rs::WINDOWS_1255),
    (1256, encoding_rs::WINDOWS_1256),
    (1257, encoding_rs::WINDOWS_1257),
    (1258, encoding_rs::WINDOWS_1258),
];

/// Read a text in whatever encoding it is in: UTF-8 or UTF-16 with a
/// byte-order mark, then UTF-8, then a guess among legacy encodings from
/// the text's bytes (by `chardetng`, Firefox's detector). The guess can be
/// wrong for short texts; [`decode`] reads a text in a given code page.
pub fn decode_auto(bytes: &[u8]) -> (String, Detected) {
    if let Some((encoding, bom)) = encoding_rs::Encoding::for_bom(bytes) {
        let (text, _) = encoding.decode_without_bom_handling(&bytes[bom..]);
        return (text.into_owned(), Detected::Unicode(encoding.name()));
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return (text.to_owned(), Detected::Unicode("UTF-8"));
    }
    let mut detector = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Deny);
    detector.feed(bytes, true);
    let encoding = detector.guess(None, chardetng::Utf8Detection::Deny);
    let code_page = CODE_PAGES.iter().find(|&&(_, e)| e == encoding).map(|&(cp, _)| cp);
    match code_page.and_then(|cp| Some((decode(bytes, cp)?, cp))) {
        Some((text, cp)) => (text, Detected::CodePage(cp)),
        None => {
            let (text, _) = encoding.decode_without_bom_handling(bytes);
            (text.into_owned(), Detected::Other(encoding.name()))
        }
    }
}

/// Decode text in a Windows code page Makebook offers (874, 932, 936, 949,
/// 950, 1250–1258). For the single-byte pages, bytes the page leaves
/// undefined become U+0000, as in Makebook's tables; for the double-byte
/// pages, see `decode_double_byte`. `None` for other code pages.
pub fn decode(bytes: &[u8], code_page: u16) -> Option<String> {
    if code_page == 1252 {
        return Some(decode_cp1252(bytes));
    }
    let &(_, encoding) = CODE_PAGES.iter().find(|&&(cp, _)| cp == code_page)?;
    if matches!(code_page, 932 | 936 | 949 | 950) {
        return Some(decode_double_byte(bytes, code_page, encoding));
    }
    let (text, _) = encoding.decode_without_bom_handling(bytes);
    if code_page >= 1250 || code_page == 874 {
        // Single-byte pages, matched to Makebook's tables: an undefined byte
        // decodes to U+FFFD or a C1 control here. Makebook's 874, 1257 and
        // 1258 tables keep the C1 control; the others leave the byte
        // unmapped (U+0000). A few bytes differ outright.
        let keep_c1 = matches!(code_page, 874 | 1257 | 1258);
        let fixed = |b: u8| -> Option<char> {
            match (code_page, b) {
                (874, 0xDB..=0xDE) => char::from_u32(0xF8C1 + u32::from(b - 0xDB)),
                (874, 0xFC..=0xFF) => char::from_u32(0xF8C5 + u32::from(b - 0xFC)),
                (1257, 0xA1) => Some('\u{F8FC}'),
                (1257, 0xA5) => Some('\u{F8FD}'),
                (1255, 0xCA) => Some('\0'),
                _ => None,
            }
        };
        Some(
            bytes
                .iter()
                .zip(text.chars())
                .map(|(&b, c)| match fixed(b) {
                    Some(f) => f,
                    None if c == '\u{FFFD}' => if keep_c1 && (0x80..0xA0).contains(&b) { char::from(b) } else { '\0' },
                    None if ('\u{80}'..='\u{9F}').contains(&c) && !keep_c1 => '\0',
                    None => c,
                })
                .collect(),
        )
    } else {
        Some(text.into_owned())
    }
}

/// Where Makebook's tables for the double-byte pages (Windows' own
/// mappings) differ from encoding_rs (WHATWG's): `(code page, first code,
/// last code, first character)`, consecutive codes mapping to consecutive
/// characters, or all to U+0000. Mostly user-defined areas, which Windows
/// maps to the Private Use Area; Big5 extensions cp950 lacks; and in cp950
/// the control bytes, which Makebook's table leaves unmapped (CR and LF
/// are kept: Makebook finds line ends before looking characters up).
#[rustfmt::skip]
const DOUBLE_BYTE_EXCEPTIONS: &[(u16, u16, u16, u16)] = &[
    (932, 0x8540, 0x8540, 0x30FB), (932, 0x8640, 0x8640, 0x30FB), (932, 0xEB40, 0xEB40, 0x30FB),
    (932, 0xEC40, 0xEC40, 0x30FB), (932, 0xEF40, 0xEF40, 0x30FB),
    (936, 0xA2E3, 0xA2E3, 0xE76C), (936, 0xA3A0, 0xA3A0, 0xE5E5), (936, 0xA6D9, 0xA6DF, 0xE78D),
    (936, 0xA6EC, 0xA6ED, 0xE794), (936, 0xA6F3, 0xA6F3, 0xE796), (936, 0xA8BC, 0xA8BC, 0xE7C7),
    (936, 0xA8BF, 0xA8BF, 0xE7C8), (936, 0xA989, 0xA995, 0xE7E7), (936, 0xFE50, 0xFE50, 0xE815),
    (936, 0xFE54, 0xFE6B, 0xE819), (936, 0xFE6D, 0xFE75, 0xE832), (936, 0xFE77, 0xFE7E, 0xE83C),
    (936, 0xFE80, 0xFE90, 0xE844), (936, 0xFE92, 0xFEA0, 0xE856),
    (949, 0xA2E6, 0xA2E7, 0x0000), (949, 0xC9A1, 0xC9FE, 0xE000), (949, 0xFEA1, 0xFEFE, 0xE05E),
    (950, 0x0001, 0x0009, 0x0000), (950, 0x000B, 0x000C, 0x0000), (950, 0x000E, 0x001F, 0x0000),
    (950, 0x8140, 0x817E, 0xEEB8), (950, 0x81A1, 0x81FE, 0xEEF7), (950, 0x8240, 0x827E, 0xEF55),
    (950, 0x82A1, 0x82FE, 0xEF94), (950, 0x8340, 0x837E, 0xEFF2), (950, 0x83A1, 0x83FE, 0xF031),
    (950, 0x8440, 0x847E, 0xF08F), (950, 0x84A1, 0x84FE, 0xF0CE), (950, 0x8540, 0x857E, 0xF12C),
    (950, 0x85A1, 0x85FE, 0xF16B), (950, 0x8640, 0x867E, 0xF1C9), (950, 0x86A1, 0x86FE, 0xF208),
    (950, 0x8740, 0x877E, 0xF266), (950, 0x87A1, 0x87FE, 0xF2A5), (950, 0x8840, 0x887E, 0xF303),
    (950, 0x88A1, 0x88FE, 0xF342), (950, 0x8940, 0x897E, 0xF3A0), (950, 0x89A1, 0x89FE, 0xF3DF),
    (950, 0x8A40, 0x8A7E, 0xF43D), (950, 0x8AA1, 0x8AFE, 0xF47C), (950, 0x8B40, 0x8B7E, 0xF4DA),
    (950, 0x8BA1, 0x8BFE, 0xF519), (950, 0x8C40, 0x8C7E, 0xF577), (950, 0x8CA1, 0x8CFE, 0xF5B6),
    (950, 0x8D40, 0x8D7E, 0xF614), (950, 0x8DA1, 0x8DFE, 0xF653), (950, 0x8E40, 0x8E7E, 0xE311),
    (950, 0x8EA1, 0x8EFE, 0xE350), (950, 0x8F40, 0x8F7E, 0xE3AE), (950, 0x8FA1, 0x8FFE, 0xE3ED),
    (950, 0x9040, 0x907E, 0xE44B), (950, 0x90A1, 0x90FE, 0xE48A), (950, 0x9140, 0x917E, 0xE4E8),
    (950, 0x91A1, 0x91FE, 0xE527), (950, 0x9240, 0x927E, 0xE585), (950, 0x92A1, 0x92FE, 0xE5C4),
    (950, 0x9340, 0x937E, 0xE622), (950, 0x93A1, 0x93FE, 0xE661), (950, 0x9440, 0x947E, 0xE6BF),
    (950, 0x94A1, 0x94FE, 0xE6FE), (950, 0x9540, 0x957E, 0xE75C), (950, 0x95A1, 0x95FE, 0xE79B),
    (950, 0x9640, 0x967E, 0xE7F9), (950, 0x96A1, 0x96FE, 0xE838), (950, 0x9740, 0x977E, 0xE896),
    (950, 0x97A1, 0x97FE, 0xE8D5), (950, 0x9840, 0x987E, 0xE933), (950, 0x98A1, 0x98FE, 0xE972),
    (950, 0x9940, 0x997E, 0xE9D0), (950, 0x99A1, 0x99FE, 0xEA0F), (950, 0x9A40, 0x9A7E, 0xEA6D),
    (950, 0x9AA1, 0x9AFE, 0xEAAC), (950, 0x9B40, 0x9B7E, 0xEB0A), (950, 0x9BA1, 0x9BFE, 0xEB49),
    (950, 0x9C40, 0x9C7E, 0xEBA7), (950, 0x9CA1, 0x9CFE, 0xEBE6), (950, 0x9D40, 0x9D7E, 0xEC44),
    (950, 0x9DA1, 0x9DFE, 0xEC83), (950, 0x9E40, 0x9E7E, 0xECE1), (950, 0x9EA1, 0x9EFE, 0xED20),
    (950, 0x9F40, 0x9F7E, 0xED7E), (950, 0x9FA1, 0x9FFE, 0xEDBD), (950, 0xA040, 0xA07E, 0xEE1B),
    (950, 0xA0A1, 0xA0FE, 0xEE5A), (950, 0xA3C0, 0xA3E1, 0x0000), (950, 0xC6A1, 0xC6FE, 0xF6B1),
    (950, 0xC740, 0xC77E, 0xF70F), (950, 0xC7A1, 0xC7FE, 0xF74E), (950, 0xC840, 0xC87E, 0xF7AC),
    (950, 0xC8A1, 0xC8FE, 0xF7EB), (950, 0xF9FE, 0xF9FE, 0x2593), (950, 0xFA40, 0xFA7E, 0xE000),
    (950, 0xFAA1, 0xFAFE, 0xE03F), (950, 0xFB40, 0xFB7E, 0xE09D), (950, 0xFBA1, 0xFBFE, 0xE0DC),
    (950, 0xFC40, 0xFC7E, 0xE13A), (950, 0xFCA1, 0xFCFE, 0xE179), (950, 0xFD40, 0xFD7E, 0xE1D7),
    (950, 0xFDA1, 0xFDFE, 0xE216), (950, 0xFE40, 0xFE7E, 0xE274), (950, 0xFEA1, 0xFEFE, 0xE2B3),
];

/// Makebook's reader for the double-byte pages: every byte of 0x80 or more
/// starts a pair (so the half-width katakana of 932, single bytes there,
/// are read in pairs), and a pair its table lacks is U+0000. A lead byte
/// at the end, or followed by a zero byte, ends the text.
fn decode_double_byte(bytes: &[u8], code_page: u16, encoding: &'static encoding_rs::Encoding) -> String {
    let pair = |b: &[u8]| -> char {
        let code = b.iter().fold(0u16, |a, &x| a << 8 | u16::from(x));
        if let Some(&(_, first, _, c)) = DOUBLE_BYTE_EXCEPTIONS.iter().find(|e| e.0 == code_page && (e.1..=e.2).contains(&code)) {
            return if c == 0 { '\0' } else { char::from_u32(u32::from(c) + u32::from(code - first)).unwrap_or('\0') };
        }
        let (text, malformed) = encoding.decode_without_bom_handling(b);
        let mut chars = text.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) if !malformed => c,
            _ => '\0',
        }
    };
    let mut out = String::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b < 0x80 {
            // ASCII is itself, but for cp950's control bytes (see
            // DOUBLE_BYTE_EXCEPTIONS).
            let control = matches!(b, 0x01..=0x09 | 0x0B | 0x0C | 0x0E..=0x1F);
            out.push(if code_page == 950 && control { '\0' } else { char::from(b) });
            i += 1;
            continue;
        }
        match bytes.get(i + 1) {
            Some(&n) if n != 0 => out.push(pair(&[b, n])),
            _ => break,
        }
        i += 2;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cp1252() {
        assert_eq!(decode_cp1252(b"\x93Hi\x94 \x80\x81\xE9"), "\u{201C}Hi\u{201D} \u{20AC}\0\u{E9}");
    }

    #[test]
    fn source_detection() {
        assert_eq!(decode_source("caf\u{e9}".as_bytes()), "caf\u{e9}");
        assert_eq!(decode_source(b"caf\xE9"), "caf\u{e9}");
        assert_eq!(decode_source(b"\xEF\xBB\xBFhi"), "hi");
    }

    #[test]
    fn decode_auto_reads_unicode_and_guesses_the_rest() {
        assert_eq!(decode_auto("caf\u{e9}".as_bytes()), ("caf\u{e9}".into(), Detected::Unicode("UTF-8")));
        assert_eq!(decode_auto(b"\xFF\xFEh\0i\0"), ("hi".into(), Detected::Unicode("UTF-16LE")));
        assert_eq!(decode_auto(b"\xEF\xBB\xBFhi"), ("hi".into(), Detected::Unicode("UTF-8")));
        let samples = [
            (932, "吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。"),
            (936, "这是第一段。我们今天去公园散步，天气很好。"),
            (949, "첫 번째 단락입니다. 오늘은 날씨가 좋습니다."),
            (1251, "Он сказал, что придёт завтра утром, если погода будет хорошей."),
            (1255, "פסקה ראשונה. היום מזג האוויר יפה ואנחנו הולכים לטייל."),
            (1256, "الفصل الأول. الطقس جميل اليوم ونحن نذهب في نزهة."),
        ];
        for (cp, text) in samples {
            let &(_, encoding) = CODE_PAGES.iter().find(|&&(c, _)| c == cp).unwrap();
            let (bytes, _, _) = encoding.encode(text);
            assert_eq!(decode_auto(&bytes), (text.into(), Detected::CodePage(cp)), "code page {cp}");
        }
    }
}
