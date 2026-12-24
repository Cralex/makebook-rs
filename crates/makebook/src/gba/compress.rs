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

/// Shortest match Makebook emits; shorter repeats stay literals.
const MIN_MATCH: usize = 5;
/// Longest match (length symbol 285).
const MAX_MATCH: usize = 259;
/// Runs of at least this many equal frequencies are written as `FF n v`.
const MIN_RUN: usize = 4;
/// Longest run written as one `FF n v` (n = 0xFF would mean a literal 255).
const MAX_RUN: usize = 254;

enum Token {
    Literal(u8),
    Match { len: usize, dist: usize },
}

/// Greedy LZ77 the way Makebook does it: at each position take the longest
/// match of at least `MIN_MATCH` bytes anywhere earlier in the block,
/// preferring the earliest on ties. Quadratic, but blocks are ≤ 4 KiB.
fn lz77(data: &[u8]) -> Vec<Token> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let limit = MAX_MATCH.min(data.len() - i);
        let (mut best_len, mut best_start) = (0, 0);
        if limit >= MIN_MATCH {
            for start in 0..i {
                let len = (0..limit).take_while(|&k| data[start + k] == data[i + k]).count();
                if len > best_len {
                    (best_len, best_start) = (len, start);
                    if len == limit {
                        break;
                    }
                }
            }
        }
        if best_len >= MIN_MATCH {
            out.push(Token::Match { len: best_len, dist: i - best_start });
            i += best_len;
        } else {
            out.push(Token::Literal(data[i]));
            i += 1;
        }
    }
    out
}

/// Symbol and extra bits (count, value) for a value in a base/extra table.
fn code_for(table: &[(u16, u8)], value: usize) -> (usize, u8, u32) {
    let idx = table.iter().rposition(|&(base, _)| usize::from(base) <= value).expect("value below table");
    let (base, extra) = table[idx];
    (idx, extra, (value - usize::from(base)) as u32)
}

/// Scale counts to fit in a byte: divide by (max / 255 + 1), keeping at
/// least 1 for any symbol that occurs.
fn scale(counts: &[u32]) -> Vec<u32> {
    let div = counts.iter().max().copied().unwrap_or(0) / 255 + 1;
    counts.iter().map(|&c| if c == 0 { 0 } else { (c / div).max(1) }).collect()
}

fn write_frequencies(out: &mut Vec<u8>, freqs: &[u32]) {
    let mut i = 0;
    while i < freqs.len() {
        let v = freqs[i];
        let run = freqs[i..].iter().take(MAX_RUN).take_while(|&&f| f == v).count();
        if run >= MIN_RUN {
            out.extend([0xFF, run as u8, v as u8]);
            i += run;
        } else {
            if v == 0xFF {
                out.extend([0xFF, 0xFF]);
            } else {
                out.push(v as u8);
            }
            i += 1;
        }
    }
}

/// The code (bits, length) of every symbol of a tree, MSB first.
fn codes(tree: &Tree) -> Vec<(u32, u32)> {
    let mut out = vec![(0, 0); tree.leaves];
    if tree.children.is_empty() {
        return out;
    }
    let mut stack = vec![(tree.root, 0u32, 0u32)];
    while let Some((node, bits, len)) = stack.pop() {
        if node < tree.leaves {
            out[node] = (bits, len);
        } else {
            let (zero, one) = tree.children[node - tree.leaves];
            stack.push((zero, bits << 1, len + 1));
            stack.push((one, bits << 1 | 1, len + 1));
        }
    }
    out
}

struct BitWriter {
    out: Vec<u8>,
    acc: u32,
    count: u32,
}

impl BitWriter {
    fn put(&mut self, value: u32, n: u32) {
        for b in (0..n).rev() {
            self.acc = self.acc << 1 | (value >> b & 1);
            self.count += 1;
            if self.count == 8 {
                self.out.push(self.acc as u8);
                (self.acc, self.count) = (0, 0);
            }
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.count > 0 {
            self.out.push((self.acc << (8 - self.count)) as u8);
        }
        self.out
    }
}

/// Compress one block of book text as Makebook 4.92 does.
pub fn compress(data: &[u8]) -> Vec<u8> {
    let tokens = lz77(data);
    let mut lit_count = vec![0u32; LIT_SYMBOLS];
    let mut dist_count = vec![0u32; DIST_SYMBOLS];
    for t in &tokens {
        match *t {
            Token::Literal(b) => lit_count[usize::from(b)] += 1,
            Token::Match { len, dist } => {
                lit_count[END_OF_BLOCK + 1 + code_for(&LENGTHS, len).0] += 1;
                dist_count[code_for(&DISTANCES, dist).0] += 1;
            }
        }
    }
    lit_count[END_OF_BLOCK] += 1;
    // With no matches Makebook still gives distance symbol 0 a frequency of
    // 1, so the distance tree is never empty.
    if dist_count.iter().all(|&c| c == 0) {
        dist_count[0] = 1;
    }
    let (lit_freq, dist_freq) = (scale(&lit_count), scale(&dist_count));

    let mut header = Vec::new();
    write_frequencies(&mut header, &lit_freq);
    write_frequencies(&mut header, &dist_freq);
    let lit_codes = codes(&build_tree(&lit_freq));
    let dist_codes = codes(&build_tree(&dist_freq));

    let mut w = BitWriter { out: header, acc: 0, count: 0 };
    for t in &tokens {
        match *t {
            Token::Literal(b) => {
                let (bits, n) = lit_codes[usize::from(b)];
                w.put(bits, n);
            }
            Token::Match { len, dist } => {
                let (sym, extra, value) = code_for(&LENGTHS, len);
                let (bits, n) = lit_codes[END_OF_BLOCK + 1 + sym];
                w.put(bits, n);
                w.put(value, extra.into());
                let (sym, extra, value) = code_for(&DISTANCES, dist);
                let (bits, n) = dist_codes[sym];
                w.put(bits, n);
                w.put(value, extra.into());
            }
        }
    }
    let (bits, n) = lit_codes[END_OF_BLOCK];
    w.put(bits, n);
    w.finish()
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

    #[test]
    fn tree_can_leave_out_a_symbol() {
        // Distance frequencies of a small CJK block: 10 and 12 merge into
        // a node of weight 2, which then replaces 8 (weight 4) as the
        // lightest without 8 becoming the second: 8 is left out of the tree
        // although the block uses it. Makebook writes such blocks anyway.
        let mut f = [0u32; 30];
        (f[8], f[10], f[12]) = (4, 1, 1);
        let codes = codes(&build_tree(&f));
        assert_eq!(codes[8].1, 0);
        assert_eq!((codes[10].1, codes[12].1), (1, 1));
    }
}
