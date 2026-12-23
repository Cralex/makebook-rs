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
