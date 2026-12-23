use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use makebook::Font;

#[derive(Parser)]
#[command(name = "makebook", version, about = "Make Game Boy / Game Boy Advance ebook ROMs")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Work with Makebook fonts (.gbf)
    #[command(subcommand)]
    Font(FontCommand),
    /// Inspect book ROMs made by Makebook
    #[command(subcommand)]
    Book(BookCommand),
}

#[derive(Subcommand)]
enum BookCommand {
    /// Print the lines of a GBA book, with engine codes shown as {xx}
    Text { file: PathBuf },
}

#[derive(Subcommand)]
enum FontCommand {
    /// Show a font's header and glyph statistics
    Info { file: PathBuf },
    /// Print glyphs as text art
    Show {
        file: PathBuf,
        /// Characters to show
        text: String,
    },
    /// Convert a font to the current (v1) format
    Convert { input: PathBuf, output: PathBuf },
}

fn load(path: &PathBuf) -> Result<Font> {
    let data = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    Font::parse(&data).with_context(|| format!("loading {}", path.display()))
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Font(FontCommand::Info { file }) => {
            let f = load(&file)?;
            let drawn = f.glyphs.iter().filter(|g| g.rows.iter().any(|&r| r != 0)).count();
            let combining = f.glyphs.iter().filter(|g| g.combining).count();
            println!("name:      {}", f.name);
            println!("height:    {} px", f.height);
            println!("glyphs:    {drawn} with pixels, {combining} combining");
            println!("reserved:  {:02x?}", f.reserved);
        }
        Command::Font(FontCommand::Show { file, text }) => {
            let f = load(&file)?;
            for c in text.chars() {
                let Some(g) = f.glyph(c) else { continue };
                println!("U+{:04X} {c:?} width {}{}", c as u32, g.width, if g.combining { " (combining)" } else { "" });
                for y in 0..f.height {
                    let row: String = (0..g.width.max(1)).map(|x| if g.pixel(x, y) { '█' } else { '·' }).collect();
                    println!("  {row}");
                }
            }
        }
        Command::Font(FontCommand::Convert { input, output }) => {
            let f = load(&input)?;
            std::fs::write(&output, f.to_bytes()?).with_context(|| format!("writing {}", output.display()))?;
        }
        Command::Book(BookCommand::Text { file }) => {
            let rom = std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
            let lines = makebook::gba::Book::new(&rom)?.lines()?;
            for (n, line) in lines.iter().enumerate() {
                let text: String = line
                    .iter()
                    .map(|&b| if (0x20..0x7F).contains(&b) { char::from(b).to_string() } else { format!("{{{b:02x}}}") })
                    .collect();
                println!("{n:5} {text}");
            }
        }
    }
    Ok(())
}
