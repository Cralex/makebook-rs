//! A read-only view of a GBA book: the field table and what it points to.

/// GBA cartridge ROM address of file offset 0.
pub const ROM_BASE: u32 = 0x0800_0000;
/// File offset of the field table.
pub const TABLE: usize = 0x1_0000;

/// Field table offsets (see `docs/formats.md`).
pub mod field {
    pub const LINE_HEIGHT: usize = 0x08;
    pub const GLYPHS: usize = 0x28;
    pub const TITLE: usize = 0x2C;
    pub const AUTHOR: usize = 0x30;
    pub const TEXT_BASE: usize = 0x34;
    pub const LINE_COUNT: usize = 0x38;
    pub const LOOKUP: usize = 0x3C;
    pub const LOOKUP_STEP: usize = 0x40;
    pub const BLOCKS: usize = 0x44;
    pub const HEADINGS: usize = 0x48;
    pub const VOLUMES: usize = 0x4C;
    pub const SPLASHES: usize = 0x50;
    pub const SPLASH_COUNT: usize = 0x54;
    pub const PICTURE_OFFSETS: usize = 0x58;
    pub const PICTURES: usize = 0x5C;
    pub const PICTURE_COUNT: usize = 0x60;
    pub const LINKS: usize = 0x64;
    pub const SONG_OFFSETS: usize = 0x7C;
    pub const SONGS: usize = 0x80;
    pub const SONG_COUNT: usize = 0x84;
    pub const MUSIC: usize = 0x90;
    /// This project's reader: the `~i` line + 1, or 0.
    pub const INDEX: usize = 0x98;
}

/// Where this project's reader keeps [`MARKER`], after the title and author
/// areas the builder fills.
pub const MARKER_AT: usize = TABLE + 0x300;
/// Marks a ROM as this project's reader rather than Makebook's. The last
/// digit is its version: 2 added glyph codes `81 nn` to `8F nn`.
pub const MARKER: &[u8; 20] = b"makebook-rs reader 2";
/// The marker without its version.
pub const MARKER_NAME: &[u8] = b"makebook-rs reader ";
/// Length of this project's reader template: the book data starts here.
pub const TEMPLATE_END: usize = TABLE + 0x400;

/// Size of a text block record.
const BLOCK_LEN: usize = 13;
/// Size of a glyph record.
const GLYPH_LEN: usize = 33;

/// One record of the block table: a run of lines stored together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub first_line: u32,
    pub line_count: u32,
    /// Offset of the block's data from the text base.
    pub offset: u32,
    pub size: u32,
    pub compressed: bool,
}

/// A glyph: an advance width and 16 rows of 16 pixels, bit 15 leftmost.
#[derive(Clone, Copy, Debug)]
pub struct Glyph<'a> {
    pub width: u32,
    /// Drawn where the pen is, without moving it (Hebrew points).
    pub combining: bool,
    rows: &'a [u8],
}

impl Glyph<'_> {
    pub fn row(&self, y: usize) -> u16 {
        match self.rows.get(2 * y..2 * y + 2) {
            Some(b) => u16::from_be_bytes([b[0], b[1]]),
            None => 0,
        }
    }
}

/// A picture record.
#[derive(Clone, Copy, Debug)]
pub struct Picture<'a> {
    pub width: u32,
    pub height: u32,
    pub pixels: Pixels<'a>,
}

#[derive(Clone, Copy, Debug)]
pub enum Pixels<'a> {
    /// BGR555, little-endian, top row first.
    Bgr555(&'a [u8]),
    /// A JPEG file, which this reader doesn't decode.
    Jpeg,
}

/// A splash screen record (this project's reader only): u16 width, u16
/// height, u16 frames to show (0 = until a button is pressed), u16 flags
/// (bit 0: the pixels are LZ77-compressed for the GBA BIOS), then the
/// BGR555 pixels.
#[derive(Clone, Copy, Debug)]
pub struct Splash<'a> {
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    pub lz77: bool,
    pub data: &'a [u8],
}

/// A book ROM. On a GBA `rom` is the whole cartridge address space.
#[derive(Clone, Copy)]
pub struct Book<'a> {
    rom: &'a [u8],
}

impl<'a> Book<'a> {
    pub const fn new(rom: &'a [u8]) -> Self {
        Book { rom }
    }

    pub fn u32_at(&self, off: usize) -> u32 {
        match self.rom.get(off..off + 4) {
            Some(b) => u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            None => 0,
        }
    }

    fn u16_at(&self, off: usize) -> u32 {
        match self.rom.get(off..off + 2) {
            Some(b) => u32::from(u16::from_le_bytes([b[0], b[1]])),
            None => 0,
        }
    }

    /// A field of the table.
    pub fn field(&self, field: usize) -> u32 {
        self.u32_at(TABLE + field)
    }

    /// The file offset a ROM address points to, if it is in the ROM.
    pub fn offset(&self, address: u32) -> Option<usize> {
        let off = address.checked_sub(ROM_BASE)? as usize;
        (off < self.rom.len()).then_some(off)
    }

    /// The ROM from where a pointer field points.
    pub fn at(&self, field: usize) -> &'a [u8] {
        self.offset(self.field(field)).map_or(&[], |o| &self.rom[o..])
    }

    /// Whether the ROM is this project's reader (with the features
    /// Makebook's lacks, such as splash screens).
    pub fn is_ours(&self) -> bool {
        self.rom.get(MARKER_AT..MARKER_AT + MARKER_NAME.len()) == Some(MARKER_NAME)
    }

    pub fn line_count(&self) -> u32 {
        self.field(field::LINE_COUNT)
    }

    /// Pixel rows a line takes, 1–32.
    pub fn line_height(&self) -> u32 {
        self.field(field::LINE_HEIGHT).clamp(1, 32)
    }

    /// Glyph `index` of the book's table: 0–0x5F are ASCII from the space,
    /// 0x60 + 256 × p + n the glyph of code `8p n`.
    pub fn glyph(&self, index: usize) -> Glyph<'a> {
        let table = self.at(field::GLYPHS);
        match table.get(index * GLYPH_LEN..(index + 1) * GLYPH_LEN) {
            Some(r) => Glyph { width: u32::from(r[0] & 0x1F), combining: r[0] & 0x80 != 0, rows: &r[1..] },
            None => Glyph { width: 0, combining: false, rows: &[] },
        }
    }

    /// A length-prefixed string a field points to, in the text's encoding.
    pub fn string(&self, field: usize) -> &'a [u8] {
        let s = self.at(field);
        match s.first() {
            Some(&n) => s.get(1..1 + usize::from(n)).unwrap_or(&[]),
            None => &[],
        }
    }

    pub fn title(&self) -> &'a [u8] {
        self.string(field::TITLE)
    }

    pub fn author(&self) -> &'a [u8] {
        self.string(field::AUTHOR)
    }

    /// A u32 list ended by −1 (the `~c` lines and the volume starts).
    pub fn line_list(&self, field: usize) -> LineList<'a> {
        LineList { data: self.at(field) }
    }

    /// Block `index` of the block table, if there is one.
    pub fn block(&self, index: usize) -> Option<Block> {
        let r = self.at(field::BLOCKS).get(index * BLOCK_LEN..(index + 1) * BLOCK_LEN)?;
        let first_line = u32::from_le_bytes([r[0], r[1], r[2], r[3]]);
        if first_line == u32::MAX {
            return None;
        }
        Some(Block {
            first_line,
            line_count: u32::from(u16::from_le_bytes([r[4], r[5]])),
            offset: u32::from_le_bytes([r[6], r[7], r[8], r[9]]),
            size: u32::from(u16::from_le_bytes([r[10], r[11]])),
            compressed: r[12] & 1 != 0,
        })
    }

    /// The stored bytes of a block.
    pub fn block_data(&self, b: &Block) -> &'a [u8] {
        let base = self.at(field::TEXT_BASE);
        base.get(b.offset as usize..(b.offset + b.size) as usize).unwrap_or(&[])
    }

    /// The block to start searching from for `line`.
    pub fn lookup(&self, line: u32) -> usize {
        let step = self.field(field::LOOKUP_STEP).max(1);
        let t = self.at(field::LOOKUP);
        let i = (line / step) as usize;
        match t.get(4 * i..4 * i + 4) {
            Some(b) => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize,
            None => 0,
        }
    }

    pub fn picture(&self, n: u32) -> Option<Picture<'a>> {
        if n >= self.field(field::PICTURE_COUNT) {
            return None;
        }
        let offsets = self.at(field::PICTURE_OFFSETS);
        let o = offsets.get(4 * n as usize..4 * n as usize + 4)?;
        let o = u32::from_le_bytes([o[0], o[1], o[2], o[3]]) as usize;
        let r = self.at(field::PICTURES).get(o..)?;
        let (kind, width, height) = (*r.first()?, u32::from(*r.get(1)?), u32::from(*r.get(2)?));
        let pixels = match kind {
            1 => Pixels::Bgr555(r.get(3..3 + (2 * width * height) as usize)?),
            _ => Pixels::Jpeg,
        };
        Some(Picture { width, height, pixels })
    }

    /// The line marked `~i` (the book's index), in books built on this
    /// project's reader.
    pub fn index_line(&self) -> Option<u32> {
        let v = if self.is_ours() { self.field(field::INDEX) } else { 0 };
        v.checked_sub(1).filter(|&l| l < self.line_count())
    }

    pub fn splash_count(&self) -> u32 {
        if self.is_ours() { self.field(field::SPLASH_COUNT) } else { 0 }
    }

    pub fn splash(&self, n: u32) -> Option<Splash<'a>> {
        if n >= self.splash_count() {
            return None;
        }
        let table = self.at(field::SPLASHES);
        let p = table.get(4 * n as usize..4 * n as usize + 4)?;
        let off = self.offset(u32::from_le_bytes([p[0], p[1], p[2], p[3]]))?;
        Some(Splash {
            width: self.u16_at(off),
            height: self.u16_at(off + 2),
            frames: self.u16_at(off + 4),
            lz77: self.u16_at(off + 6) & 1 != 0,
            data: &self.rom[off + 8..],
        })
    }

    /// The line link `n` goes to, if it has a target.
    pub fn link_target(&self, n: u32) -> Option<u32> {
        let t = self.at(field::LINKS);
        let b = t.get(4 * n as usize..4 * n as usize + 4)?;
        let line = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        (line < self.line_count()).then_some(line)
    }

    pub fn song_count(&self) -> u32 {
        self.field(field::SONG_COUNT)
    }

    /// Song `n`: its percussion channel and its MIDI file (which runs on
    /// to the end of the ROM; the file says how long it is).
    pub fn song(&self, n: u32) -> Option<(u8, &'a [u8])> {
        if n >= self.song_count() {
            return None;
        }
        let b = self.at(field::SONG_OFFSETS).get(4 * n as usize..4 * n as usize + 4)?;
        let off = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
        let song = self.at(field::SONGS).get(off..)?;
        Some((*song.first()?, &song[1..]))
    }

    /// Music record `i` (see "+0x90" in `docs/formats.md`): line and song,
    /// or None if it is all `FF`.
    fn music_record(&self, i: usize) -> Option<(u32, u32)> {
        let r = self.at(field::MUSIC).get(12 * i..12 * i + 12)?;
        let word = |at: usize| u32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]]);
        (r.iter().any(|&b| b != 0xFF)).then(|| (word(0), word(8)))
    }

    /// A song number from a record, if the book has it.
    fn known_song(&self, song: u32) -> Option<u32> {
        (song < self.song_count()).then_some(song)
    }

    /// The song for the splash screens (`~ms`).
    pub fn splash_song(&self) -> Option<u32> {
        self.music_record(0).and_then(|(_, s)| self.known_song(s))
    }

    /// The song for the cover (`~mc`).
    pub fn cover_song(&self) -> Option<u32> {
        self.music_record(1).and_then(|(_, s)| self.known_song(s))
    }

    /// The background music at `line` (`~mt`): None if no `~mt` comes
    /// before it, Some(None) if the last one stops the music.
    pub fn text_song(&self, line: u32) -> Option<Option<u32>> {
        let mut song = None;
        let mut i = 2;
        while let Some((at, s)) = self.music_record(i) {
            if at > line {
                break;
            }
            song = Some(self.known_song(s));
            i += 1;
        }
        song
    }
}

/// Lines from a list ended by −1.
#[derive(Clone)]
pub struct LineList<'a> {
    data: &'a [u8],
}

impl Iterator for LineList<'_> {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        let b = self.data.get(..4)?;
        let v = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        self.data = &self.data[4..];
        (v != u32::MAX).then_some(v)
    }
}
