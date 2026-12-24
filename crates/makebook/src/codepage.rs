//! Text encodings for source files.
//!
//! Makebook 4.92 reads text in a Windows code page and looks glyphs up by
//! Unicode. Bytes the code page leaves undefined all map to U+0000, which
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

/// Makebook's right-to-left code pages: Hebrew and Arabic.
pub fn is_right_to_left(code_page: u16) -> bool {
    matches!(code_page, 1255 | 1256)
}

/// Decode text in a Windows code page Makebook offers (874, 932, 936, 949,
/// 950, 1250–1258). For the single-byte pages, bytes the page leaves
/// undefined become U+0000, as in Makebook's tables. `None` for other code
/// pages.
pub fn decode(bytes: &[u8], code_page: u16) -> Option<String> {
    if code_page == 1252 {
        return Some(decode_cp1252(bytes));
    }
    let encoding = match code_page {
        874 => encoding_rs::WINDOWS_874,
        932 => encoding_rs::SHIFT_JIS,
        936 => encoding_rs::GBK,
        949 => encoding_rs::EUC_KR,
        950 => encoding_rs::BIG5,
        1250 => encoding_rs::WINDOWS_1250,
        1251 => encoding_rs::WINDOWS_1251,
        1253 => encoding_rs::WINDOWS_1253,
        1254 => encoding_rs::WINDOWS_1254,
        1255 => encoding_rs::WINDOWS_1255,
        1256 => encoding_rs::WINDOWS_1256,
        1257 => encoding_rs::WINDOWS_1257,
        1258 => encoding_rs::WINDOWS_1258,
        _ => return None,
    };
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
}
