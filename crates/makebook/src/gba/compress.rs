//! Makebook's text compression (4.7 and later).
//!
//! A Deflate-like scheme: LZ77 matches coded with two Huffman trees over the
//! Deflate alphabets (286 literal/length symbols, 30 distance symbols). It
//! differs from Deflate in three ways:
//!
//! * The header stores byte-sized symbol *frequencies*, run-length coded,
//!   and the decoder builds the trees from them ([`build_tree`]).
//! * Bits are read most-significant first.
//! * Length symbol 285 means 259, not 258.

use crate::Error;

const LIT_SYMBOLS: usize = 286;
const DIST_SYMBOLS: usize = 30;
const END_OF_BLOCK: usize = 256;

/// (base, extra bits) for length symbols 257–285.
const LENGTHS: [(u16, u8); 29] = [
    (3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0),
    (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2),
    (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4),
    (131, 5), (163, 5), (195, 5), (227, 5), (259, 0),
];

/// (base, extra bits) for distance symbols 0–29 (as in Deflate).
const DISTANCES: [(u16, u8); 30] = [
    (1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (7, 1), (9, 2), (13, 2),
    (17, 3), (25, 3), (33, 4), (49, 4), (65, 5), (97, 5), (129, 6), (193, 6),
    (257, 7), (385, 7), (513, 8), (769, 8), (1025, 9), (1537, 9), (2049, 10), (3073, 10),
    (4097, 11), (6145, 11), (8193, 12), (12289, 12), (16385, 13), (24577, 13),
];

fn truncated() -> Error {
    Error::Format("compressed text is truncated".into())
}

/// Read `n` run-length coded frequencies: a byte other than 0xFF is one
/// frequency; `FF FF` is a frequency of 255; `FF n v` is `n` copies of `v`.
fn read_frequencies(data: &[u8], pos: &mut usize, n: usize) -> Result<Vec<u32>, Error> {
    let mut next = || {
        let b = *data.get(*pos).ok_or_else(truncated)?;
        *pos += 1;
        Ok::<u8, Error>(b)
    };
    let mut out = Vec::with_capacity(n);
    while out.len() < n {
        match next()? {
            0xFF => match next()? {
                0xFF => out.push(0xFF),
                count => {
                    let v = next()?;
                    out.extend(std::iter::repeat_n(u32::from(v), count.into()));
                }
            },
            b => out.push(b.into()),
        }
    }
    out.truncate(n);
    Ok(out)
}

/// A Huffman tree. Nodes below `leaves` are symbols; node `i >= leaves`
/// has children `children[i - leaves]` (taken on bit 0 and bit 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tree {
    leaves: usize,
    root: usize,
    children: Vec<(usize, usize)>,
}

/// Build a tree from symbol frequencies the way Makebook's engine does.
///
/// Each step merges two nonzero-weight nodes, scanning in index order: a
/// node lighter than the current lightest becomes the lightest (the old
/// lightest is *not* demoted), otherwise a node lighter than the second
/// becomes the second. Ties keep the earlier node. An encoder must match
/// this exactly for the engine to decode its output.
pub(crate) fn build_tree(freqs: &[u32]) -> Tree {
    let leaves = freqs.len();
    let mut weight: Vec<u32> = freqs.to_vec();
    let mut children = Vec::new();
    loop {
        let (mut lo, mut second) = (None::<usize>, None::<usize>);
        let w = |i: Option<usize>, weight: &[u32]| i.map_or(0xFFFF, |i| weight[i]);
        for i in 0..weight.len() {
            let wi = weight[i];
            if wi == 0 {
                continue;
            }
            if wi < w(lo, &weight) {
                lo = Some(i);
            } else if wi < w(second, &weight) {
                second = Some(i);
            }
        }
        let (Some(a), Some(b)) = (lo, second) else {
            return Tree { leaves, root: (leaves + children.len()).saturating_sub(1), children };
        };
        weight.push(weight[a] + weight[b]);
        weight[a] = 0;
        weight[b] = 0;
        children.push((a, b));
    }
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u32,
    count: u32,
}

impl BitReader<'_> {
    /// Read `n` (1–24) bits, most significant first. Like the engine, reads
    /// zeros past the end of the data.
    fn bits(&mut self, n: u32) -> u32 {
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
            node = if self.bits(1) != 0 { one } else { zero };
            steps += 1;
            if steps > 64 || self.pos > self.data.len() + 4 {
                return Err(truncated());
            }
        }
        Ok(node)
    }
}

/// Decompress one block of book text.
pub fn decompress(data: &[u8]) -> Result<Vec<u8>, Error> {
    let mut pos = 0;
    let lit = build_tree(&read_frequencies(data, &mut pos, LIT_SYMBOLS)?);
    let dist = build_tree(&read_frequencies(data, &mut pos, DIST_SYMBOLS)?);
    // A tree with no merges (for example no LZ77 matches, so no distance
    // codes) has a leaf as its root, as in the engine; it is never read.
    let mut r = BitReader { data, pos, buf: 0, count: 0 };
    let mut out = Vec::new();
    loop {
        let s = r.symbol(&lit)?;
        match s {
            0..END_OF_BLOCK => out.push(s as u8),
            END_OF_BLOCK => return Ok(out),
            _ => {
                let (base, extra) = LENGTHS[s - END_OF_BLOCK - 1];
                let len = usize::from(base) + if extra > 0 { r.bits(extra.into()) as usize } else { 0 };
                let (dbase, dextra) = DISTANCES[r.symbol(&dist)?];
                let d = usize::from(dbase) + if dextra > 0 { r.bits(dextra.into()) as usize } else { 0 };
                if d > out.len() {
                    return Err(Error::Format("compressed text refers before its start".into()));
                }
                for _ in 0..len {
                    out.push(out[out.len() - d]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frequencies_run_length() {
        let mut pos = 0;
        let f = read_frequencies(&[5, 0xFF, 3, 7, 0xFF, 0xFF, 1], &mut pos, 6).unwrap();
        assert_eq!(f, [5, 7, 7, 7, 255, 1]);
        assert_eq!(pos, 7);
    }

    #[test]
    fn tree_builder_quirk() {
        // Weights 1, 3, 2: 1 is lightest, 3 becomes second, then 2 replaces
        // it. Merges symbols 0 and 2, as a correct search would.
        assert_eq!(build_tree(&[1, 3, 2]).children[0], (0, 2));
        // Weights 2, 1, 3: 1 replaces 2 as lightest but 2 is not demoted to
        // second, so 3 becomes second. Merges symbols 1 and 2, where a
        // correct search would merge 1 and 0.
        assert_eq!(build_tree(&[2, 1, 3]).children[0], (1, 2));
    }
}
