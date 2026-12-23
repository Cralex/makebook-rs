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
    /// Make and inspect book ROMs
    #[command(subcommand)]
    Book(BookCommand),
}

#[derive(Subcommand)]
enum BookCommand {
    /// Make a GBA book from a text file
    Build(BuildArgs),
    /// Print the lines of a GBA book, with engine codes shown as {xx}
    Text { file: PathBuf },
}

#[derive(clap::Args)]
struct BuildArgs {
    /// Source text (UTF-8, or Windows-1252 if not valid UTF-8)
    input: PathBuf,
    /// Output ROM [default: the input with the extension .gba]
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Reader engine template (book.gba from Makebook 4.92b)
    #[arg(long)]
    template: PathBuf,
    /// Font (.gbf)
    #[arg(long)]
    font: PathBuf,
    /// Instrument file for books with songs (midiinst.dat from Makebook
    /// 4.92b) [default: midiinst.dat beside the template, if there]
    #[arg(long)]
    instruments: Option<PathBuf>,
    /// Title shown by the reader [default: the input's file name]
    #[arg(long)]
    title: Option<String>,
    /// Author line shown by the reader
    #[arg(long, default_value = "by Author")]
    author: String,
    /// Cartridge header title, up to 18 characters [default: "BR" and the
    /// title's first 10 letters, digits or spaces, in capitals]
    #[arg(long)]
    cart_title: Option<String>,
    /// Name written to the user name field
    #[arg(long, default_value = "")]
    user_name: String,
    /// Newlines that end a paragraph (1 or 2)
    #[arg(long, default_value_t = 2, value_parser = clap::value_parser!(u8).range(1..=2))]
    newlines: u8,
    /// Don't pad the ROM to a power-of-two size
    #[arg(long)]
    no_pad: bool,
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
        Command::Book(BookCommand::Build(a)) => {
            let template = std::fs::read(&a.template).with_context(|| format!("reading {}", a.template.display()))?;
            let font = load(&a.font)?;
            let raw = std::fs::read(&a.input).with_context(|| format!("reading {}", a.input.display()))?;
            let source = makebook::codepage::decode_source(&raw);
            let stem = a.input.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let title = a.title.unwrap_or(stem);
            let cart_title = a.cart_title.unwrap_or_else(|| {
                let short: String = title
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == ' ')
                    .take(10)
                    .collect();
                format!("BR{}", short.to_ascii_uppercase())
            });
            anyhow::ensure!(cart_title.is_ascii() && cart_title.len() <= 18, "the cartridge title must be at most 18 ASCII characters");
            let instruments = match &a.instruments {
                Some(p) => Some(std::fs::read(p).with_context(|| format!("reading {}", p.display()))?),
                None => a.template.parent().and_then(|d| std::fs::read(d.join("midiinst.dat")).ok()),
            };
            let opts = makebook::gba::build::Options {
                cart_title,
                title,
                author: a.author,
                user_name: a.user_name,
                newlines_per_paragraph: usize::from(a.newlines),
                pad_to_power_of_two: !a.no_pad,
                base_dir: a.input.parent().map(PathBuf::from).unwrap_or_default(),
                instruments,
                ..Default::default()
            };
            let built = makebook::gba::build::build(&template, &font, &source, &opts)?;
            for w in &built.warnings {
                eprintln!("warning: {w}");
            }
            let output = a.output.unwrap_or_else(|| a.input.with_extension("gba"));
            std::fs::write(&output, &built.rom).with_context(|| format!("writing {}", output.display()))?;
            println!("{}: {} lines, {} bytes", output.display(), built.lines.len(), built.rom.len());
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
