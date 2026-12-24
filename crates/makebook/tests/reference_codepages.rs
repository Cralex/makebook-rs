//! Checks the single-byte code page decoders against Makebook 4.92b's own
//! tables (`gbfd*.gfd`). These files are not in the repository; extract the
//! original distribution to `reference/makebook-4.92b/` (or set
//! MAKEBOOK_REFERENCE to a folder that contains it). Skips when missing.

use std::path::PathBuf;

fn dist() -> PathBuf {
    std::env::var_os("MAKEBOOK_REFERENCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../reference"))
        .join("makebook-4.92b")
}

/// The table's mappings for bytes 0x80–0xFF (unlisted bytes: U+0000).
fn table(text: &str) -> [char; 128] {
    let mut out = ['\0'; 128];
    for line in text.lines().skip(1) {
        let mut f = line.split_whitespace();
        let (Some(a), Some(b)) = (f.next(), f.next()) else { continue };
        let (Ok(a), Ok(b)) = (u32::from_str_radix(a, 16), u32::from_str_radix(b, 16)) else { continue };
        if (0x80..0x100).contains(&a) {
            out[a as usize - 0x80] = char::from_u32(b).unwrap_or('\0');
        }
    }
    out
}

#[test]
fn single_byte_code_pages_match_makebook() {
    let mut differences = Vec::new();
    for cp in [874u16, 1250, 1251, 1252, 1253, 1254, 1255, 1256, 1257, 1258] {
        let Ok(raw) = std::fs::read(dist().join(format!("gbfd{cp}.gfd"))) else {
            eprintln!("skipping: gbfd{cp}.gfd not found");
            return;
        };
        let theirs = table(&String::from_utf8_lossy(&raw));
        let bytes: Vec<u8> = (0x80..=0xFF).collect();
        let ours: Vec<char> = makebook::codepage::decode(&bytes, cp).unwrap().chars().collect();
        for (i, (&t, &o)) in theirs.iter().zip(&ours).enumerate() {
            if t != o {
                differences.push(format!("{cp} {:#04x}: Makebook U+{:04X}, ours U+{:04X}", 0x80 + i, t as u32, o as u32));
            }
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

/// Makebook's mappings for codes 0x00–0x7F and 0x8000–0xFFFF.
fn double_table(text: &str) -> std::collections::HashMap<u32, char> {
    let mut out = std::collections::HashMap::new();
    for line in text.lines().skip(1) {
        let mut f = line.split_whitespace();
        let (Some(a), Some(b)) = (f.next(), f.next()) else { continue };
        let (Ok(a), Ok(b)) = (u32::from_str_radix(a, 16), u32::from_str_radix(b, 16)) else { continue };
        out.insert(a, char::from_u32(b).unwrap_or('\0'));
    }
    out
}

#[test]
fn double_byte_code_pages_match_makebook() {
    let mut differences = Vec::new();
    for cp in [932u16, 936, 949, 950] {
        let Ok(raw) = std::fs::read(dist().join(format!("gbfd{cp}.gfd"))) else {
            eprintln!("skipping: gbfd{cp}.gfd not found");
            return;
        };
        let theirs = double_table(&String::from_utf8_lossy(&raw));
        let mut n = 0;
        for code in (0x01..0x80u32).chain(0x8001..=0xFFFF) {
            if code >= 0x8000 && code & 0xFF == 0 {
                continue;
            }
            let bytes: Vec<u8> = if code < 0x80 { vec![code as u8] } else { vec![(code >> 8) as u8, code as u8] };
            let ours = makebook::codepage::decode(&bytes, cp).unwrap();
            let mut t = theirs.get(&code).copied().unwrap_or('\0');
            if code == 0x0A || code == 0x0D {
                // Line ends are found before the table is used.
                t = char::from_u32(code).unwrap();
            }
            if ours.chars().collect::<Vec<_>>() != [t] {
                n += 1;
                if std::env::var_os("MB_ALL").is_some() || differences.len() < 40 {
                    differences.push(format!("{cp} {code:#06x}: Makebook U+{:04X}, ours {:?}", t as u32, ours));
                }
            }
        }
        eprintln!("{cp}: {n} differences");
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
