//! Makes the music player's tables (`music.rs`): the instrument waves, the
//! pitch table and the noise for drums. They are computed here, with
//! floating point, so the reader only looks them up.

use std::f64::consts::PI;
use std::fmt::Write;

/// Samples a second: the GBA's 16.78 MHz clock over a timer period of 924.
const RATE: f64 = 16_777_216.0 / 924.0;

/// Single-cycle waves, by their harmonics: (harmonic, amplitude).
fn waves() -> Vec<(&'static str, Vec<(u32, f64)>)> {
    let series = |n: u32, f: &dyn Fn(u32) -> f64| (1..=n).map(|h| (h, f(h))).collect::<Vec<_>>();
    vec![
        ("SINE", vec![(1, 1.0)]),
        ("PIANO", vec![(1, 1.0), (2, 0.55), (3, 0.35), (4, 0.25), (5, 0.15), (6, 0.1), (7, 0.05)]),
        ("MALLET", vec![(1, 1.0), (3, 0.15), (4, 0.3), (10, 0.08)]),
        ("ORGAN", vec![(1, 1.0), (2, 0.7), (3, 0.5), (4, 0.4), (6, 0.25), (8, 0.2)]),
        ("GUITAR", vec![(1, 1.0), (2, 0.6), (3, 0.45), (4, 0.3), (5, 0.25), (6, 0.15), (7, 0.1)]),
        ("BASS", vec![(1, 1.0), (2, 0.5), (3, 0.25), (4, 0.1)]),
        ("SAW", series(12, &|h| 1.0 / f64::from(h))),
        ("BRASS", vec![(1, 1.0), (2, 0.8), (3, 0.6), (4, 0.5), (5, 0.35), (6, 0.25), (7, 0.15), (8, 0.1)]),
        ("REED", vec![(1, 1.0), (3, 0.5), (5, 0.3), (7, 0.2), (9, 0.1)]),
        ("FLUTE", vec![(1, 1.0), (2, 0.15), (3, 0.05)]),
        ("SQUARE", series(15, &|h| if h % 2 == 1 { 1.0 / f64::from(h) } else { 0.0 })),
        ("TRIANGLE", series(9, &|h| if h % 2 == 1 { (if h % 4 == 1 { 1.0 } else { -1.0 }) / f64::from(h * h) } else { 0.0 })),
    ]
}

fn main() {
    let mut out = String::new();
    out.push_str("// Made by build.rs.\n\n");

    // Waves of 256 samples, scaled to a peak of 120.
    let waves = waves();
    for (i, (name, harmonics)) in waves.iter().enumerate() {
        let raw: Vec<f64> = (0..256)
            .map(|s| {
                let t = f64::from(s) / 256.0 * 2.0 * PI;
                harmonics.iter().map(|&(h, a)| a * (t * f64::from(h)).sin()).sum()
            })
            .collect();
        let peak = raw.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        writeln!(out, "pub const {name}: usize = {i};").unwrap();
        let _ = writeln!(out, "const WAVE_{i}: [i8; 256] = {:?};", raw.iter().map(|v| (v / peak * 120.0).round() as i8).collect::<Vec<_>>());
    }
    writeln!(out, "static WAVES: [[i8; 256]; {}] = [{}];", waves.len(), (0..waves.len()).map(|i| format!("WAVE_{i}")).collect::<Vec<_>>().join(", ")).unwrap();

    // Phase steps for a 256-sample wave (2^32 a cycle), for notes 120 to
    // 132 in 1/64 semitones; lower octaves shift them right.
    let steps: Vec<u32> = (0..768)
        .map(|i| {
            let note = 120.0 + f64::from(i) / 64.0;
            let f = 440.0 * 2f64.powf((note - 69.0) / 12.0);
            (f / RATE * 4_294_967_296.0).round() as u32
        })
        .collect();
    writeln!(out, "static PITCH: [u32; 768] = {steps:?};").unwrap();

    // White noise, from a 16-bit LFSR, at about the same loudness.
    let mut lfsr = 0xACE1u16;
    let noise: Vec<i8> = (0..4096)
        .map(|_| {
            let bit = (lfsr ^ (lfsr >> 2) ^ (lfsr >> 3) ^ (lfsr >> 5)) & 1;
            lfsr = (lfsr >> 1) | (bit << 15);
            (i32::from(lfsr as u8 as i8) * 7 / 8) as i8
        })
        .collect();
    writeln!(out, "static NOISE: [i8; 4096] = {noise:?};").unwrap();

    let path = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("music_tables.rs");
    std::fs::write(path, out).unwrap();
    println!("cargo:rerun-if-changed=build.rs");
}
