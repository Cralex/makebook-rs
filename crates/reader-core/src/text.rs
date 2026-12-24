//! Lines of a book, one decompressed block at a time.

use crate::book::Book;
use crate::decompress::{self, Scratch};

/// Largest block the reader holds. Makebook's blocks are at most 4,096
/// bytes decompressed; this leaves room for other builders.
pub const BLOCK_MAX: usize = 8192;

/// Bytes of an unpacked splash screen: a full screen of 16-bit pixels.
pub const PICTURE_MAX: usize = 240 * 160 * 2;

/// The block in memory and where its lines start, and room to unpack a
/// splash screen (they show before any text is read). All zeros is a valid
/// `Text` holding nothing (the GBA reader keeps one in zeroed memory).
#[repr(C)]
pub struct Text {
    data: [u8; BLOCK_MAX],
    /// Start of each line's length byte in `data`, then the end.
    starts: [u16; BLOCK_MAX + 1],
    /// Whether a block is held.
    loaded: bool,
    first_line: u32,
    lines: u32,
    scratch: Scratch,
    picture: [u8; PICTURE_MAX],
}

impl Text {
    pub const fn new() -> Self {
        Text {
            data: [0; BLOCK_MAX],
            starts: [0; BLOCK_MAX + 1],
            loaded: false,
            first_line: 0,
            lines: 0,
            scratch: Scratch::new(),
            picture: [0; PICTURE_MAX],
        }
    }

    /// Room to unpack a picture into.
    pub fn picture(&mut self) -> &mut [u8; PICTURE_MAX] {
        &mut self.picture
    }

    /// Drop the block held (for another book).
    pub fn forget(&mut self) {
        self.loaded = false;
        self.lines = 0;
    }

    /// Line `n` of the book: its stored bytes. Empty past the end, or if
    /// its block can't be read.
    pub fn line(&mut self, book: &Book, n: u32) -> &[u8] {
        if n >= book.line_count() {
            return &[];
        }
        if !self.loaded || n < self.first_line || n >= self.first_line + self.lines {
            self.load(book, n);
        }
        let i = (n - self.first_line) as usize;
        if i + 1 >= self.starts.len() || n < self.first_line || i >= self.lines as usize {
            return &[];
        }
        let (start, end) = (usize::from(self.starts[i]) + 1, usize::from(self.starts[i + 1]));
        self.data.get(start..end).unwrap_or(&[])
    }

    fn load(&mut self, book: &Book, n: u32) {
        let mut index = book.lookup(n);
        let block = loop {
            match book.block(index) {
                Some(b) if n < b.first_line + b.line_count => break b,
                Some(_) => index += 1,
                None => {
                    self.forget();
                    return;
                }
            }
        };
        let stored = book.block_data(&block);
        let len = if block.compressed {
            decompress::decompress(stored, &mut self.data, &mut self.scratch).unwrap_or(0)
        } else {
            let len = stored.len().min(BLOCK_MAX);
            self.data[..len].copy_from_slice(&stored[..len]);
            len
        };
        let mut p = 0;
        let mut count = 0;
        while count < block.line_count as usize && p < len {
            self.starts[count] = p as u16;
            p += 1 + usize::from(self.data[p]);
            count += 1;
        }
        self.starts[count] = p.min(len) as u16;
        self.loaded = true;
        self.first_line = block.first_line;
        self.lines = count as u32;
    }
}

impl Default for Text {
    fn default() -> Self {
        Self::new()
    }
}
