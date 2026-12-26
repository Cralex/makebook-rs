//! Run a GB ROM in an emulator, press buttons, and save the screen as PNG.
//!
//! gb-shot ROM OUT.png [--dmg] [--keys a,down*3,...] [--wait FRAMES]
//!
//! Each key is pressed for 4 frames, then released and the ROM given
//! `--wait` frames (default 60) to draw, or as many as `key~frames` says. Several outputs: give OUT as a
//! pattern with `#` (out-#.png) and keys separated by `/` to save after
//! each group (`a/down/down`).
//!
//! `--time KEY` presses KEY once after the other keys and prints how many
//! frames pass from the press until the screen stops changing.
//!
//! `--sav FILE` keeps the cartridge RAM in FILE: loaded at the start if it
//! exists, written at the end.

use mizu_core::{GameBoy, GameBoyConfig, JoypadButton};

fn button(name: &str) -> JoypadButton {
    match name {
        "a" => JoypadButton::A,
        "b" => JoypadButton::B,
        "start" => JoypadButton::Start,
        "select" => JoypadButton::Select,
        "up" => JoypadButton::Up,
        "down" => JoypadButton::Down,
        "left" => JoypadButton::Left,
        "right" => JoypadButton::Right,
        _ => panic!("unknown button {name}"),
    }
}

fn save(gb: &GameBoy, path: &str) {
    let rgb = gb.screen_buffer();
    let file = std::fs::File::create(path).expect("create output");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), 160, 144);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(rgb).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut rom = None;
    let mut out = None;
    let mut dmg = false;
    let mut keys = String::new();
    let mut wait = 60;
    let mut time = None;
    let mut sav = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--dmg" => dmg = true,
            "--keys" => {
                i += 1;
                keys = args[i].clone();
            }
            "--sav" => {
                i += 1;
                sav = Some(std::path::PathBuf::from(&args[i]));
            }
            "--time" => {
                i += 1;
                time = Some(args[i].clone());
            }
            "--wait" => {
                i += 1;
                wait = args[i].parse().expect("--wait frames");
            }
            a if rom.is_none() => rom = Some(a.to_string()),
            a => out = Some(a.to_string()),
        }
        i += 1;
    }
    let (rom, out) = (rom.expect("ROM"), out.expect("output"));
    let dir = std::env::temp_dir().join(format!("gb-shot-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut gb = GameBoy::builder(&rom)
        .config(GameBoyConfig { is_dmg: dmg })
        .sram_file(sav.clone().unwrap_or_else(|| dir.join("save.sav")))
        .save_on_shutdown(sav.is_some())
        .build()
        .expect("load ROM");
    let run = |gb: &mut GameBoy, frames: u32| {
        for _ in 0..frames {
            gb.clock_for_frame();
        }
    };
    run(&mut gb, wait);
    let groups: Vec<&str> = keys.split('/').collect();
    for (n, group) in groups.iter().enumerate() {
        for k in group.split(',').filter(|k| !k.is_empty()) {
            let (k, after) = match k.split_once('~') {
                Some((k, w)) => (k, w.parse().expect("frames")),
                None => (k, wait),
            };
            let (name, times) = match k.split_once('*') {
                Some((n, t)) => (n, t.parse().expect("count")),
                None => (k, 1),
            };
            for _ in 0..times {
                gb.press_joypad(button(name));
                run(&mut gb, 4);
                gb.release_joypad(button(name));
                run(&mut gb, after);
            }
        }
        let path = if out.contains('#') { out.replace('#', &n.to_string()) } else { out.clone() };
        save(&gb, &path);
    }
    if let Some(key) = time {
        // Count frames from the press to the last one that changed the screen.
        let mut last = gb.screen_buffer().to_vec();
        let mut changed = 0;
        gb.press_joypad(button(&key));
        for frame in 1..=600 {
            if frame == 4 {
                gb.release_joypad(button(&key));
            }
            gb.clock_for_frame();
            let now = gb.screen_buffer();
            if now != last.as_slice() {
                changed = frame;
                last = now.to_vec();
            }
            if frame - changed > 60 {
                break;
            }
        }
        println!("{changed} frames");
    }
    drop(gb); // writes --sav
    std::fs::remove_dir_all(&dir).ok();
}
