//! Checks against the original Makebook 4.92b fonts. These files are not in
//! the repository; extract the original distribution to `reference/` (or set
//! MAKEBOOK_REFERENCE) to run them. Tests skip when the files are missing.

use std::path::PathBuf;

use makebook::Font;

fn reference(rel: &str) -> Option<Vec<u8>> {
    let root = std::env::var_os("MAKEBOOK_REFERENCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../reference"));
    match std::fs::read(root.join(rel)) {
        Ok(d) => Some(d),
        Err(_) => {
            eprintln!("skipping: reference file {rel} not found");
            None
        }
    }
}

#[test]
fn v1_fonts_round_trip_byte_for_byte() {
    for (file, name, height) in [
        ("Font_8.gbf", "Tiny Sans", 8),
        ("Font_12.gbf", "Medium Sans", 12),
        ("Font_16.gbf", "Large Serif", 16),
        ("Font_verd_16.gbf", "Verdana", 16),
        ("F_Trd_Ch12.gbf", "Big5", 12),
    ] {
        let Some(data) = reference(&format!("makebook-4.92b/{file}")) else { continue };
        let font = Font::parse(&data).unwrap();
        assert_eq!(font.name, name, "{file}");
        assert_eq!(font.height, height, "{file}");
        assert!(font.to_bytes().unwrap() == data, "{file} did not round-trip");
    }
}

#[test]
fn hebrew_points_are_combining() {
    let Some(data) = reference("makebook-4.92b/Font_12.gbf") else { return };
    let font = Font::parse(&data).unwrap();
    assert!(font.glyph('\u{05B0}').unwrap().combining);
    assert!(!font.glyph('A').unwrap().combining);
}

#[test]
fn v0_western_font_loads() {
    let Some(data) = reference("makebook2-2.3b/FontVar1.gbf") else { return };
    let font = Font::parse(&data).unwrap();
    assert_eq!(font.name, "Variable pitch");
    assert!(font.glyph('A').unwrap().width > 0);
    assert!(font.glyph('A').unwrap().rows.iter().any(|&r| r != 0));
}
