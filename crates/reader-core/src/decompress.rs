//! Makebook's text compression, decoded without allocating.
//!
//! The same scheme as `makebook::gba::compress` (see there, and
//! `docs/formats.md`): LZ77 over two Huffman trees built from stored
//! symbol frequencies, bits read most significant first.

const LIT_SYMBOLS: usize = 286;
const DIST_SYMBOLS: usize = 30;
const END_OF_BLOCK: usize = 256;
const MAX_NODES: usize = 2 * LIT_SYMBOLS - 1;

/// (base, extra bits) for length symbols 257–285.
const LENGTHS: [(u16, u8); 29] = [
    (3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0),
    (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2),
    (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4),
    (131, 5), (163, 5), (195, 5), (227, 5), (259, 0),
];

/// (base, extra bits) for distance symbols 0–29.
const DISTANCES: [(u16, u8); 30] = [
    (1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (7, 1), (9, 2), (13, 2),
    (17, 3), (25, 3), (33, 4), (49, 4), (65, 5), (97, 5), (129, 6), (193, 6),
    (257, 7), (385, 7), (513, 8), (769, 8), (1025, 9), (1537, 9), (2049, 10), (3073, 10),
    (4097, 11), (6145, 11), (8193, 12), (12289, 12), (16385, 13), (24577, 13),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The data ends early or a code leads nowhere.
    Truncated,
    /// A match refers to before the start of the output.
    BadDistance,
    /// The output doesn't fit the buffer.
    TooLong,
}

/// A Huffman tree: nodes below `leaves` are symbols; node `i >= leaves` has
/// children `children[i - leaves]`, taken on bit 0 and bit 1.
struct Tree {
    leaves: usize,
    root: usize,
    children: [(u16, u16); LIT_SYMBOLS - 1],
}

/// Build a tree the way Makebook's engine does (see
/// `makebook::gba::compress::build_tree`).
fn build_tree(freqs: &[u32], tree: &mut Tree) {
    let leaves = freqs.len();
    let mut weight = [0u32; MAX_NODES];
    weight[..leaves].copy_from_slice(freqs);
    let mut nodes = leaves;
    let mut merges = 0;
    loop {
        let (mut lo, mut second) = (usize::MAX, usize::MAX);
        let (mut wlo, mut wsecond) = (0xFFFF, 0xFFFF);
        for (i, &wi) in weight[..nodes].iter().enumerate() {
            if wi == 0 {
                continue;
            }
            if wi < wlo {
                lo = i;
                wlo = wi;
            } else if wi < wsecond {
                second = i;
                wsecond = wi;
            }
        }
        if lo == usize::MAX || second == usize::MAX || nodes == MAX_NODES {
            tree.leaves = leaves;
            tree.root = (leaves + merges).saturating_sub(1);
            return;
        }
        weight[nodes] = wlo + wsecond;
        weight[lo] = 0;
        weight[second] = 0;
        tree.children[merges] = (lo as u16, second as u16);
        nodes += 1;
        merges += 1;
    }
}

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u32,
    count: u32,
}

impl Bits<'_> {
    /// `n` (1–24) bits, most significant first; zeros past the end.
    fn take(&mut self, n: u32) -> u32 {
        while self.count < n {
            let byte = self.data.get(self.pos).copied().unwrap_or(0);
            self.buf |= u32::from(byte) << (24 - self.count);
            self.pos += 1;
            self.count += 8;
        }
        let v = self.buf >> (32 - n);
        self.buf <<= n;
        self.count -= n;
        v
    }

    fn symbol(&mut self, tree: &Tree) -> Result<usize, Error> {
        let mut node = tree.root;
        let mut steps = 0;
        while node >= tree.leaves {
            let (zero, one) = tree.children[node - tree.leaves];
            node = usize::from(if self.take(1) != 0 { one } else { zero });
            steps += 1;
            if steps > 64 || self.pos > self.data.len() + 4 {
                return Err(Error::Truncated);
            }
        }
        Ok(node)
    }
}

/// `n` run-length coded frequencies: a byte other than 0xFF is one; `FF FF`
/// is 255; `FF n v` is `n` copies of `v`.
fn frequencies(data: &[u8], pos: &mut usize, out: &mut [u32]) -> Result<(), Error> {
    let mut next = || {
        let b = *data.get(*pos).ok_or(Error::Truncated)?;
        *pos += 1;
        Ok(b)
    };
    let mut i = 0;
    while i < out.len() {
        match next()? {
            0xFF => match next()? {
                0xFF => {
                    out[i] = 0xFF;
                    i += 1;
                }
                count => {
                    let v = u32::from(next()?);
                    for _ in 0..count {
                        if i < out.len() {
                            out[i] = v;
                            i += 1;
                        }
                    }
                }
            },
            b => {
                out[i] = u32::from(b);
                i += 1;
            }
        }
    }
    Ok(())
}

/// Scratch space for [`decompress`], about 6 KB: kept out of the stack.
pub struct Scratch {
    lit: Tree,
    dist: Tree,
}

impl Scratch {
    pub const fn new() -> Self {
        Scratch {
            lit: Tree { leaves: 0, root: 0, children: [(0, 0); LIT_SYMBOLS - 1] },
            dist: Tree { leaves: 0, root: 0, children: [(0, 0); LIT_SYMBOLS - 1] },
        }
    }
}

impl Default for Scratch {
    fn default() -> Self {
        Self::new()
    }
}

/// Decompress one block into `out`, returning its length.
pub fn decompress(data: &[u8], out: &mut [u8], scratch: &mut Scratch) -> Result<usize, Error> {
    let mut pos = 0;
    let mut freqs = [0u32; LIT_SYMBOLS];
    frequencies(data, &mut pos, &mut freqs)?;
    build_tree(&freqs, &mut scratch.lit);
    frequencies(data, &mut pos, &mut freqs[..DIST_SYMBOLS])?;
    build_tree(&freqs[..DIST_SYMBOLS], &mut scratch.dist);
    let mut bits = Bits { data, pos, buf: 0, count: 0 };
    let mut n = 0;
    loop {
        let s = bits.symbol(&scratch.lit)?;
        match s {
            0..END_OF_BLOCK => {
                *out.get_mut(n).ok_or(Error::TooLong)? = s as u8;
                n += 1;
            }
            END_OF_BLOCK => return Ok(n),
            _ => {
                let (base, extra) = LENGTHS[(s - END_OF_BLOCK - 1).min(LENGTHS.len() - 1)];
                let len = usize::from(base) + if extra > 0 { bits.take(extra.into()) as usize } else { 0 };
                let (dbase, dextra) = DISTANCES[bits.symbol(&scratch.dist)?.min(DIST_SYMBOLS - 1)];
                let d = usize::from(dbase) + if dextra > 0 { bits.take(dextra.into()) as usize } else { 0 };
                if d > n {
                    return Err(Error::BadDistance);
                }
                if n + len > out.len() {
                    return Err(Error::TooLong);
                }
                for _ in 0..len {
                    out[n] = out[n - d];
                    n += 1;
                }
            }
        }
    }
}
