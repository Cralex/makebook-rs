//! The GBA BIOS's LZ77 format (type 0x10), used for splash screens.
//!
//! A 4-byte header (0x10, then the output length in 24 bits), then groups
//! of a flag byte and eight items, high flag bit first: 0 is a literal
//! byte, 1 a match of two bytes `LD DD` copying (L + 3) bytes from D + 1
//! bytes back.

/// Where decoded bytes go. Earlier output is read back for matches, so it
/// can live anywhere, such as straight in a picture on screen.
pub trait Output {
    fn put(&mut self, i: usize, b: u8);
    fn get(&self, i: usize) -> u8;
}

impl Output for [u8] {
    fn put(&mut self, i: usize, b: u8) {
        if let Some(o) = self.get_mut(i) {
            *o = b;
        }
    }

    fn get(&self, i: usize) -> u8 {
        <[u8]>::get(self, i).copied().unwrap_or(0)
    }
}

/// Decode `data` into `out`, returning the output length.
pub fn decode<O: Output + ?Sized>(data: &[u8], out: &mut O) -> usize {
    let Some(h) = data.get(..4) else { return 0 };
    if h[0] != 0x10 {
        return 0;
    }
    let len = u32::from_le_bytes([h[1], h[2], h[3], 0]) as usize;
    let mut p = 4;
    let mut n = 0;
    while n < len {
        let Some(&flags) = data.get(p) else { break };
        p += 1;
        for bit in (0..8).rev() {
            if n >= len {
                break;
            }
            if flags & (1 << bit) == 0 {
                let Some(&b) = data.get(p) else { return n };
                out.put(n, b);
                p += 1;
                n += 1;
            } else {
                let Some(m) = data.get(p..p + 2) else { return n };
                p += 2;
                let count = usize::from(m[0] >> 4) + 3;
                let back = (usize::from(m[0] & 0xF) << 8 | usize::from(m[1])) + 1;
                if back > n {
                    return n;
                }
                for _ in 0..count.min(len - n) {
                    let b = out.get(n - back);
                    out.put(n, b);
                    n += 1;
                }
            }
        }
    }
    n
}
