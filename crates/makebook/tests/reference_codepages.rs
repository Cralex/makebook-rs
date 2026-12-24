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
