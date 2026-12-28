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
    /// Hear songs as this project's GBA reader plays them
    #[command(subcommand)]
    Song(SongCommand),
}

#[derive(Subcommand)]
enum SongCommand {
    /// Convert a MIDI file as for a book and play it with the GBA reader's
    /// player, into a WAV file (8-bit mono at 18,157 Hz, as on the GBA)
    Render {
        input: PathBuf,
        output: PathBuf,
        /// Loudness, as the reader's Music setting: loud, normal or quiet
        #[arg(long, default_value = "normal")]
        volume: String,
        /// Stop after this many seconds
        #[arg(long, default_value_t = 600)]
        seconds: u32,
        /// Convert without Makebook's MIDI bugs, as `book build --fix-midi`
        #[arg(long)]
        fix_midi: bool,
    },
}

#[derive(Subcommand)]
enum BookCommand {
    /// Make a GB or GBA book from a text file (the template says which)
    Build(Box<BuildArgs>),
    /// Print the lines of a GB or GBA book, with engine codes shown as {xx}
    Text { file: PathBuf },
    /// Show what this project's GBA reader draws for a book, after pressing
    /// some buttons, as a PNG
    Preview {
        book: PathBuf,
        output: PathBuf,
        /// Buttons to press in turn, separated by commas: a, b, select,
        /// start, right, left, up, down, r, l, each optionally `*n` to
        /// press it n times (for example `a,down*3,r`)
        #[arg(long, default_value = "")]
        keys: String,
        /// Pixels per GBA pixel
        #[arg(long, default_value_t = 2)]
        scale: u32,
    },
}

#[derive(clap::Args)]
struct BuildArgs {
    /// Source text, in any encoding: UTF-8 and UTF-16 are recognised, and
    /// an older encoding is guessed (see --code-page)
    input: PathBuf,
    /// Windows code page of the source text, as Makebook asks for when
    /// opening a file (874, 932, 936, 949, 950, 1250-1258), for when the
    /// guess is wrong. It also sets the writing, as in Makebook. A UTF-8
    /// file is read as UTF-8 whatever this says [default: guessed]
    #[arg(long)]
    code_page: Option<u16>,
    /// How to lay out the whole text: western, hebrew (right to left),
    /// arabic (right to left, letters joined), japanese, chinese or korean
    /// (lines broken at any character) [default: from the code page if
    /// given, as in Makebook; otherwise each paragraph from the script most
    /// of it is in, and paragraphs with no letters from the whole text's]
    #[arg(long)]
    writing: Option<makebook::Writing>,
    /// Output ROM [default: the input with the extension .gb or .gba]
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Reader engine template: book.gb or book.gba from Makebook 4.92b
    /// [default: this project's GBA reader, or GB reader with --gb]
    #[arg(long)]
    template: Option<PathBuf>,
    /// Make a GB book, on this project's GB reader (without --template)
    #[arg(long)]
    gb: bool,
    /// A picture (PNG, BMP or JPEG, at most 240×160, or 160×144 in four
    /// greys for GB) to show when the book starts; give it more than once
    /// for several, shown in turn. Needs this project's reader
    #[arg(long)]
    splash: Vec<PathBuf>,
    /// Seconds to show each --splash picture; 0 waits for a button
    #[arg(long, default_value_t = 0.0)]
    splash_seconds: f32,
    /// Font: a .gbf file, or a built-in font: ark-pixel-10, ark-pixel-12
    /// (larger), pocket-8 (8-pixel lines, Western European) or unifont
    /// [default: pocket-8 for GB books when it has every letter of the
    /// text, else ark-pixel-10, or unifont for text mostly in Chinese,
    /// Japanese or Korean; any of them with unifont for characters it
    /// lacks. GB books on Makebook's template need a font of yours]
    #[arg(long)]
    font: Option<PathBuf>,
    /// Instrument file for GBA books with songs on Makebook's template
    /// (midiinst.dat from Makebook 4.92b; not needed for the built-in
    /// reader) [default: midiinst.dat beside the template, if there]
    #[arg(long)]
    instruments: Option<PathBuf>,
    /// Convert songs without Makebook's MIDI bugs (tempo events misread,
    /// System Exclusive mishandled, long gaps wrapping, timing a little
    /// fast), so they play at their real speed. Without it, songs are
    /// converted exactly as Makebook converts them
    #[arg(long)]
    fix_midi: bool,
    /// Title shown by the reader (a GB book's first row) [default: the
    /// input's file name]
    #[arg(long)]
    title: Option<String>,
    /// Author line shown by the reader (a GB book's second row)
    #[arg(long, default_value = "by Author")]
    author: String,
    /// Cartridge header title, up to 18 characters (15 for GB) [default:
    /// "BR" and, for GBA, the title's first 10 letters, digits or spaces;
    /// for GB, its first 13 characters; in capitals]
    #[arg(long)]
    cart_title: Option<String>,
    /// Name written to the GBA user name field
    #[arg(long, default_value = "")]
    user_name: String,
    /// Paragraph indent in pixels [default: 13; for Chinese writing
    /// (code pages 936 and 950), the font's height × 2 + 3, as Makebook sets it]
    #[arg(long)]
    indent: Option<u8>,
    /// Newlines that end a paragraph (1 or 2)
    #[arg(long, default_value_t = 2, value_parser = clap::value_parser!(u8).range(1..=2))]
    newlines: u8,
    /// Don't pad a GBA ROM to a power-of-two size
    #[arg(long)]
    no_pad: bool,
    /// Don't compress a GBA book's text (Makebook's "Compress text"
    /// unchecked)
    #[arg(long)]
    no_compress: bool,
    /// Font for italics (`~*italic~/*`), drawn at the code points of the
    /// characters (see `font remap`). Characters it lacks are drawn by
    /// slanting the regular glyph [default: all slanted]
    #[arg(long)]
    italic_font: Option<PathBuf>,
    /// Font for characters --font leaves empty (a .gbf file or a built-in
    /// font's name); give it more than once to try several in order
    #[arg(long)]
    fallback_font: Vec<PathBuf>,
    /// Font for bold (`~**bold~/**`), likewise. Characters it lacks are
    /// drawn by thickening the regular glyph [default: all thickened]
    #[arg(long)]
    bold_font: Option<PathBuf>,
    /// Also read Markdown's emphasis: `*italic*`, `_italic_`, `**bold**`,
    /// `__bold__` and `***both***`, and `\*` as a literal `*`
    #[arg(long)]
    markdown: bool,
    /// Center the title and author lines with leading spaces, as
    /// Makebook's "Centralise Title" button does
    #[arg(long)]
    center_title: bool,
    /// Language of the reader's scroll bar: a name (English, French,
    /// Hebrew, Icons, ...) or its number
    #[arg(long, default_value = "English")]
    scroll_language: String,
    /// The scroll bar's four labels on this project's GB reader, in place of
    /// the language's: Line, Page, Chapter and Volume, separated by commas
    /// (such as "Ligne,Page,Chap.,Vol.")
    #[arg(long)]
    scroll_labels: Option<String>,
    /// GB "Splash Count" (0-9; Makebook always writes 3)
    #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u8).range(0..=9))]
    splash_count: u8,
    /// GB cartridge type byte (standard header code) [default: 0x1B, MBC5 +
    /// RAM + battery]
    #[arg(long, value_parser = parse_byte)]
    cart_type: Option<u8>,
    /// GB RAM size byte (standard header code) [default: 1]
    #[arg(long, value_parser = parse_byte)]
    ram_size: Option<u8>,
}

fn parse_byte(s: &str) -> std::result::Result<u8, String> {
    let r = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => u8::from_str_radix(h, 16),
        None => s.parse(),
    };
    r.map_err(|e| e.to_string())
}

fn scroll_language(s: &str) -> Result<u8> {
    if let Ok(n) = s.parse::<u8>() {
        anyhow::ensure!(usize::from(n) < makebook::gb::SCROLL_LANGUAGES.len(), "no scroll-bar language {n}");
        return Ok(n);
    }
    makebook::gb::SCROLL_LANGUAGES
        .iter()
        .position(|l| l.eq_ignore_ascii_case(s))
        .map(|n| n as u8)
        .with_context(|| format!("unknown scroll-bar language {s:?}; one of: {}", makebook::gb::SCROLL_LANGUAGES.join(", ")))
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
    /// Empty the glyphs of a range of characters, such as
    /// --range 4E00-9FFF
    Clear {
        input: PathBuf,
        output: PathBuf,
        /// First and last code point, in hex; give it more than once for
        /// several ranges
        #[arg(long, required = true)]
        range: Vec<String>,
    },
    /// Make a font from a BDF bitmap font, as many free pixel fonts are
    /// published, or from text art (as `font show` prints glyphs, after
    /// `name:` and `height:` lines; see crates/makebook/src/art.rs). BDF
    /// glyphs keep the font's baseline; glyphs over 16 pixels wide and
    /// characters beyond U+FFFF are left out
    Import {
        input: PathBuf,
        output: PathBuf,
        /// The font's name [default: the BDF's family name and size]
        #[arg(long)]
        name: Option<String>,
        /// Line height in pixels, at most 16; rows beyond the font's
        /// ascent and descent go below, as line spacing
        #[arg(long)]
        height: Option<u8>,
        /// Rows from the top of the line to the baseline [default: the
        /// font's ascent]; less moves glyphs up, past empty rows
        #[arg(long)]
        ascent: Option<u8>,
    },
    /// Move glyphs to other characters: the nth character of --from goes
    /// to the nth of --to, and characters of --from not in --to are left
    /// empty. For example, to make an italic font (for --italic-font) from
    /// one that draws italics in place of accented letters
    Remap {
        input: PathBuf,
        output: PathBuf,
        /// Characters whose glyphs move
        #[arg(long)]
        from: String,
        /// Where they go, as many characters as --from
        #[arg(long)]
        to: String,
    },
}

/// A font file, or a built-in font by name.
fn load(path: &PathBuf) -> Result<Font> {
    if !path.exists() {
        if let Some(b) = path.to_str().and_then(makebook::builtin::Builtin::by_name) {
            return Ok(b.font());
        }
    }
    let data = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    Font::parse(&data).with_context(|| format!("loading {}", path.display()))
}

/// Source text: UTF-8 if it has a byte-order mark or is valid UTF-8 with
/// non-ASCII characters, otherwise the given code page.
fn decode(raw: &[u8], code_page: u16) -> Result<String> {
    if let Some(rest) = raw.strip_prefix(b"\xEF\xBB\xBF") {
        return Ok(String::from_utf8_lossy(rest).into_owned());
    }
    if let Ok(s) = std::str::from_utf8(raw) {
        return Ok(s.to_owned());
    }
    makebook::codepage::decode(raw, code_page).with_context(|| format!("code page {code_page} is not one Makebook offers"))
}

/// A Game Boy ROM, by the Nintendo logo at 0x104 (a GBA ROM has its own
/// logo at 0x04).
/// Run the reader's core over `book` with `keys` pressed, and write the
/// screen as a PNG.
fn preview(book: &[u8], output: &std::path::Path, keys: &str, scale: u32) -> Result<()> {
    use makebook_reader_core::ui::{key, Reader, SCREEN_H, SCREEN_W};
    let mut text = Box::new(makebook_reader_core::text::Text::new());
    let mut reader = Reader::new(makebook_reader_core::Book::new(book), &mut text);
    let mut px = vec![0u16; (SCREEN_W * SCREEN_H) as usize];
    let mut frame = makebook_reader_core::draw::Frame { px: &mut px, stride: SCREEN_W as usize, width: SCREEN_W, height: SCREEN_H };
    reader.draw(&mut frame);
    let mut press = |bits: u16, frame: &mut makebook_reader_core::draw::Frame| {
        for k in [bits, 0] {
            if reader.tick(k, k) {
                reader.draw(frame);
            }
        }
    };
    for token in keys.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        let (name, times) = match token.split_once('*') {
            Some((n, t)) => (n, t.parse::<u32>().with_context(|| format!("bad count in {token:?}"))?),
            None => (token, 1),
        };
        let bits = match name.to_ascii_lowercase().as_str() {
            "a" => key::A,
            "b" => key::B,
            "select" => key::SELECT,
            "start" => key::START,
            "right" => key::RIGHT,
            "left" => key::LEFT,
            "up" => key::UP,
            "down" => key::DOWN,
            "r" => key::R,
            "l" => key::L,
            _ => anyhow::bail!("unknown button {name:?}"),
        };
        for _ in 0..times {
            press(bits, &mut frame);
        }
    }
    let (w, h) = (SCREEN_W as u32 * scale, SCREEN_H as u32 * scale);
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let c = px[(y / scale * SCREEN_W as u32 + x / scale) as usize];
            let ch = |v: u16| ((v & 31) * 255 / 31) as u8;
            rgb.extend([ch(c), ch(c >> 5), ch(c >> 10)]);
        }
    }
    let file = std::fs::File::create(output).with_context(|| format!("writing {}", output.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgb);
    enc.write_header()?.write_image_data(&rgb)?;
    Ok(())
}

/// Play a MIDI file through the reader's player into a WAV file.
fn render_song(input: &std::path::Path, output: &std::path::Path, volume: &str, seconds: u32, fix_midi: bool) -> Result<()> {
    use makebook_reader_core::music::{Player, RATE, SAMPLES};
    let level = match volume {
        "loud" => 0,
        "normal" => 1,
        "quiet" => 2,
        _ => anyhow::bail!("--volume is loud, normal or quiet"),
    };
    let file = std::fs::read(input).with_context(|| format!("reading {}", input.display()))?;
    let how = if fix_midi { makebook::midi::Conversion::Fixed } else { makebook::midi::Conversion::Makebook };
    let song = makebook::midi::convert_with(&file, how).with_context(|| format!("converting {}", input.display()))?;
    let mut player = Player::new();
    player.set_volume(level);
    player.play(&song.midi, song.percussion, false);
    let mut pcm = Vec::new();
    let mut frame = [0i8; SAMPLES];
    let (mut clipped, mut peak) = (0usize, 0i32);
    for _ in 0..seconds * 60 {
        player.frame();
        player.mix(&mut frame);
        for &s in &frame {
            peak = peak.max(i32::from(s).abs());
            clipped += usize::from(s == 127 || s == -128);
            pcm.push((s as u8) ^ 0x80);
        }
        if !player.playing() && frame.iter().all(|&s| s == 0) {
            break;
        }
    }
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend(b"RIFF");
    wav.extend((36 + pcm.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes()); // PCM
    wav.extend(1u16.to_le_bytes()); // mono
    wav.extend(RATE.to_le_bytes());
    wav.extend(RATE.to_le_bytes()); // bytes a second
    wav.extend(1u16.to_le_bytes()); // bytes a sample
    wav.extend(8u16.to_le_bytes()); // bits a sample
    wav.extend(b"data");
    wav.extend((pcm.len() as u32).to_le_bytes());
    wav.extend(&pcm);
    std::fs::write(output, wav).with_context(|| format!("writing {}", output.display()))?;
    println!(
        "{}: {:.1} s, percussion channel {}, peak {peak} of 127, {:.2}% of samples clipped",
        output.display(),
        pcm.len() as f64 / f64::from(RATE),
        song.percussion + 1,
        clipped as f64 * 100.0 / pcm.len().max(1) as f64
    );
    Ok(())
}

fn is_gb(rom: &[u8]) -> bool {
    rom.get(0x104..0x108) == Some(&[0xCE, 0xED, 0x66, 0x66])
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
        Command::Font(FontCommand::Remap { input, output, from, to }) => {
            let pairs: Vec<(char, char)> = from.chars().zip(to.chars()).collect();
            anyhow::ensure!(from.chars().count() == to.chars().count(), "--from and --to must have as many characters");
            let mut f = load(&input)?;
            f.remap(&pairs);
            std::fs::write(&output, f.to_bytes()?).with_context(|| format!("writing {}", output.display()))?;
        }
        Command::Font(FontCommand::Import { input, output, name, height, ascent }) => {
            let data = std::fs::read(&input).with_context(|| format!("reading {}", input.display()))?;
            let text = String::from_utf8_lossy(&data);
            let imported = if makebook::art::is_art(&text) {
                anyhow::ensure!(height.is_none() && ascent.is_none(), "--height and --ascent are for BDF fonts; text art gives its own height");
                makebook::art::import(&text, name)
            } else {
                makebook::bdf::import(&text, &makebook::bdf::Options { name, height, ascent })
            }
            .with_context(|| format!("importing {}", input.display()))?;
            for w in &imported.warnings {
                eprintln!("warning: {w}");
            }
            std::fs::write(&output, imported.font.to_bytes()?).with_context(|| format!("writing {}", output.display()))?;
            println!(
                "{}: \"{}\", {} pixels high, {} glyphs",
                output.display(),
                imported.font.name,
                imported.font.height,
                imported.glyphs
            );
        }
        Command::Font(FontCommand::Clear { input, output, range }) => {
            let mut f = load(&input)?;
            for r in &range {
                let (a, b) = r.split_once('-').unwrap_or((r, r));
                let hex = |h: &str| u32::from_str_radix(h.trim().trim_start_matches("U+"), 16).with_context(|| format!("bad range {r:?}"));
                f.clear(hex(a)?..=hex(b)?);
            }
            std::fs::write(&output, f.to_bytes()?).with_context(|| format!("writing {}", output.display()))?;
        }
        Command::Font(FontCommand::Convert { input, output }) => {
            let f = load(&input)?;
            std::fs::write(&output, f.to_bytes()?).with_context(|| format!("writing {}", output.display()))?;
        }
        Command::Book(BookCommand::Preview { book, output, keys, scale }) => {
            let rom = std::fs::read(&book).with_context(|| format!("reading {}", book.display()))?;
            anyhow::ensure!(!is_gb(&rom), "previews are of GBA books");
            preview(&rom, &output, &keys, scale.clamp(1, 8))?;
        }
        Command::Book(BookCommand::Build(a)) => {
            let template = match &a.template {
                Some(t) => std::fs::read(t).with_context(|| format!("reading {}", t.display()))?,
                None if a.gb => makebook::gb::READER.to_vec(),
                None => makebook::gba::READER.to_vec(),
            };
            anyhow::ensure!(!a.gb || is_gb(&template), "--gb with a GBA template");
            let raw = std::fs::read(&a.input).with_context(|| format!("reading {}", a.input.display()))?;
            let (source, writing) = match a.code_page {
                Some(cp) => (decode(&raw, cp)?, a.writing.unwrap_or(makebook::Writing::from_code_page(cp))),
                None => {
                    let (source, detected) = makebook::codepage::decode_auto(&raw);
                    let writing = a.writing.unwrap_or_else(|| makebook::Writing::detect(&source));
                    eprintln!("read as {detected}, mostly {writing} (--code-page and --writing change these)");
                    (source, writing)
                }
            };
            let stem = a.input.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let title = a.title.unwrap_or(stem);
            let scroll_language = scroll_language(&a.scroll_language)?;
            let gb = is_gb(&template);
            let mut fallback_fonts: Vec<Font> = a.fallback_font.iter().map(load).collect::<Result<_>>()?;
            let font = match &a.font {
                Some(f) => load(f)?,
                None => {
                    anyhow::ensure!(
                        !gb || makebook::gb::is_ours(&template),
                        "GB books on Makebook's reader need a font of yours: give one with --font"
                    );
                    let main = makebook::builtin::default_font(&source, writing, gb);
                    if main != makebook::builtin::UNIFONT {
                        fallback_fonts.push(makebook::builtin::UNIFONT.font());
                    }
                    main.font()
                }
            };
            let typesetting = makebook::Typesetting {
                fallback_fonts,
                italic_font: a.italic_font.as_ref().map(load).transpose()?,
                bold_font: a.bold_font.as_ref().map(load).transpose()?,
                markdown: a.markdown,
                mixed_writing: a.code_page.is_none() && a.writing.is_none(),
            };
            let indent = a.indent.unwrap_or_else(|| writing.default_indent(font.height));
            let (title_text, author_text) = if a.center_title {
                let width = if gb { 160 } else { 240 };
                // Makebook leaves a GB book's second line alone when the
                // font is taller than 8 pixels.
                let author = if gb && font.height > 8 { a.author.clone() } else { font.center(&a.author, width) };
                (font.center(&title, width), author)
            } else {
                (title.clone(), a.author.clone())
            };
            anyhow::ensure!(gb || a.scroll_labels.is_none(), "--scroll-labels is for this project's GB reader");
            let splashes = a
                .splash
                .iter()
                .map(|p| {
                    Ok(makebook::gba::build::Splash {
                        image: makebook::image::Image::open(p)?,
                        frames: (a.splash_seconds * 60.0).round().clamp(0.0, 65535.0) as u16,
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            if gb {
                let cart_title = a.cart_title.unwrap_or_else(|| {
                    let t: String = title.chars().take(13).collect();
                    format!("BR{t:<13}")
                });
                anyhow::ensure!(cart_title.chars().count() <= 15, "a GB cartridge title must be at most 15 characters");
                let scroll_labels = match &a.scroll_labels {
                    Some(s) => {
                        anyhow::ensure!(makebook::gb::is_ours(&template), "--scroll-labels is for this project's GB reader");
                        let words: Vec<String> = s.split(',').map(str::to_string).collect();
                        let words: [String; 4] = words.try_into().map_err(|_| anyhow::anyhow!("--scroll-labels takes four labels, separated by commas"))?;
                        anyhow::ensure!(!words[0].is_empty(), "--scroll-labels: the first label is empty");
                        Some(words)
                    }
                    None => None,
                };
                let defaults = makebook::gb::Options::default();
                let opts = makebook::gb::Options {
                    cart_title,
                    title1: title_text,
                    title2: author_text,
                    scroll_language,
                    scroll_labels,
                    splash_count: a.splash_count,
                    splashes,
                    writing,
                    typesetting,
                    indent,
                    cart_type: a.cart_type.unwrap_or(defaults.cart_type),
                    ram_size: a.ram_size.unwrap_or(defaults.ram_size),
                    newlines_per_paragraph: usize::from(a.newlines),
                    base_dir: a.input.parent().map(PathBuf::from).unwrap_or_default(),
                };
                let built = makebook::gb::build(&template, &font, &source, &opts)?;
                for w in &built.warnings {
                    eprintln!("warning: {w}");
                }
                let output = a.output.unwrap_or_else(|| a.input.with_extension("gb"));
                std::fs::write(&output, &built.rom).with_context(|| format!("writing {}", output.display()))?;
                println!(
                    "{}: {} lines, {} bytes, {} of {} glyphs beyond ASCII",
                    output.display(),
                    built.lines.len(),
                    built.rom.len(),
                    built.glyphs.len(),
                    built.glyph_limit
                );
                return Ok(());
            }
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
                None => a.template.as_ref().and_then(|t| t.parent()).and_then(|d| std::fs::read(d.join("midiinst.dat")).ok()),
            };
            anyhow::ensure!(a.cart_type.is_none() && a.ram_size.is_none(), "--cart-type and --ram-size are for GB books");
            let opts = makebook::gba::build::Options {
                cart_title,
                title: title_text,
                author: author_text,
                scroll_language,
                writing,
                typesetting,
                indent,
                user_name: a.user_name,
                newlines_per_paragraph: usize::from(a.newlines),
                pad_to_power_of_two: !a.no_pad,
                compress_text: !a.no_compress,
                base_dir: a.input.parent().map(PathBuf::from).unwrap_or_default(),
                instruments,
                midi: if a.fix_midi { makebook::midi::Conversion::Fixed } else { makebook::midi::Conversion::Makebook },
                splashes,
                ..Default::default()
            };
            let built = makebook::gba::build::build(&template, &font, &source, &opts)?;
            for w in &built.warnings {
                eprintln!("warning: {w}");
            }
            let output = a.output.unwrap_or_else(|| a.input.with_extension("gba"));
            std::fs::write(&output, &built.rom).with_context(|| format!("writing {}", output.display()))?;
            println!(
                    "{}: {} lines, {} bytes, {} of {} glyphs beyond ASCII",
                    output.display(),
                    built.lines.len(),
                    built.rom.len(),
                    built.glyphs.len(),
                    built.glyph_limit
                );
        }
        Command::Song(SongCommand::Render { input, output, volume, seconds, fix_midi }) => {
            render_song(&input, &output, &volume, seconds, fix_midi)?;
        }
        Command::Book(BookCommand::Text { file }) => {
            let rom = std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
            let lines: Vec<Vec<u8>> = if is_gb(&rom) {
                // The first two are the title rows.
                makebook::gb::Book::new(&rom)?.lines()?.into_iter().map(|(_, l)| l).collect()
            } else {
                makebook::gba::Book::new(&rom)?.lines()?
            };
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
