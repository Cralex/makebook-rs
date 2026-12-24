//! Makebook 4.92 Game Boy Advance books.
//!
//! See `docs/formats.md` for the layout.

pub mod build;
pub mod compress;
pub mod lz77;

use crate::Error;

/// This project's reader, the template GBA books are built on unless
/// Makebook's is given. Built by `crates/reader-gba/build-rom.sh`.
pub const READER: &[u8] = include_bytes!("reader.gba");

/// GBA cartridge ROM address of file offset 0.
pub const ROM_BASE: u32 = 0x0800_0000;
/// File offset of the configuration table.
pub const TABLE: usize = 0x1_0000;

/// Configuration table field offsets.
mod field {
    pub const TEXT_BASE: usize = 0x34;
    pub const LINE_COUNT: usize = 0x38;
    pub const BLOCKS: usize = 0x44;
}

/// Size of one text block record.
const BLOCK_LEN: usize = 13;

/// One record of the block table: a run of lines stored together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextBlock {
    pub first_line: u32,
    pub line_count: u16,
    /// Offset of the block's data from the text base.
    pub offset: u32,
    /// Stored size of the block in bytes.
    pub size: u16,
    /// Bit 0: compressed. Other bits unknown.
    pub flags: u8,
}

impl TextBlock {
    fn parse(b: &[u8]) -> Self {
        TextBlock {
            first_line: u32::from_le_bytes(b[0..4].try_into().unwrap()),
            line_count: u16::from_le_bytes(b[4..6].try_into().unwrap()),
            offset: u32::from_le_bytes(b[6..10].try_into().unwrap()),
            size: u16::from_le_bytes(b[10..12].try_into().unwrap()),
            flags: b[12],
        }
    }

    pub fn compressed(&self) -> bool {
        self.flags & 1 != 0
    }
}

/// A read-only view of a GBA book ROM.
pub struct Book<'a> {
    rom: &'a [u8],
}

impl<'a> Book<'a> {
    pub fn new(rom: &'a [u8]) -> Result<Self, Error> {
        if rom.len() < TABLE + 0x100 {
            return Err(Error::Format("too small to be a Makebook GBA book".into()));
        }
        Ok(Book { rom })
    }

    fn u32_at(&self, off: usize) -> Result<u32, Error> {
        self.rom
            .get(off..off + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .ok_or_else(|| Error::Format(format!("offset {off:#x} is past the end of the ROM")))
    }

    /// A configuration table field.
    pub fn field(&self, field: usize) -> Result<u32, Error> {
        self.u32_at(TABLE + field)
    }

    /// The file offset a ROM pointer field points to.
    pub fn pointer(&self, field: usize) -> Result<usize, Error> {
        let p = self.field(field)?;
        match p.checked_sub(ROM_BASE) {
            Some(off) if (off as usize) < self.rom.len() => Ok(off as usize),
            _ => Err(Error::Format(format!("field {field:#x} = {p:#010x} is not a pointer into the ROM"))),
        }
    }

    pub fn line_count(&self) -> Result<u32, Error> {
        self.field(field::LINE_COUNT)
    }

    /// The text blocks, in order, covering all lines.
    pub fn blocks(&self) -> Result<Vec<TextBlock>, Error> {
        let total = self.line_count()?;
        let mut off = self.pointer(field::BLOCKS)?;
        let mut out = Vec::new();
        let mut covered = 0u32;
        while covered < total {
            let rec = self
                .rom
                .get(off..off + BLOCK_LEN)
                .ok_or_else(|| Error::Format("block table runs past the end of the ROM".into()))?;
            let b = TextBlock::parse(rec);
            if b.first_line != covered || b.line_count == 0 {
                return Err(Error::Format(format!("block table is inconsistent at line {covered}")));
            }
            covered += u32::from(b.line_count);
            out.push(b);
            off += BLOCK_LEN;
        }
        Ok(out)
    }

    /// The stored bytes of a text block.
    pub fn block_data(&self, block: &TextBlock) -> Result<&'a [u8], Error> {
        let start = self.pointer(field::TEXT_BASE)? + block.offset as usize;
        self.rom
            .get(start..start + usize::from(block.size))
            .ok_or_else(|| Error::Format("text block runs past the end of the ROM".into()))
    }

    /// Every line of the book in its stored (engine) encoding.
    pub fn lines(&self) -> Result<Vec<Vec<u8>>, Error> {
        let mut lines = Vec::new();
        for b in self.blocks()? {
            let raw = self.block_data(&b)?;
            let data = if b.compressed() { compress::decompress(raw)? } else { raw.to_vec() };
            let mut p = 0;
            for _ in 0..b.line_count {
                let len = usize::from(*data.get(p).ok_or_else(|| Error::Format("text block is short".into()))?);
                let line = data
                    .get(p + 1..p + 1 + len)
                    .ok_or_else(|| Error::Format("text block is short".into()))?;
                lines.push(line.to_vec());
                p += 1 + len;
            }
        }
        Ok(lines)
    }
}
