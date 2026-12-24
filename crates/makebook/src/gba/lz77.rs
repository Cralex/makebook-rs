//! The GBA BIOS's LZ77 format (type 0x10), for splash screens: see
//! `makebook_reader_core::lz77` for the format.

const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 18;
const WINDOW: usize = 4096;
/// Candidates tried per position: enough for pictures, and fast.
const CHAIN: usize = 64;

/// Compress `data` (at most 16 MB) for the BIOS's LZ77 decoders.
pub fn compress(data: &[u8]) -> Vec<u8> {
    let len = data.len().min(0xFF_FFFF);
    let data = &data[..len];
    let mut out = vec![0x10, len as u8, (len >> 8) as u8, (len >> 16) as u8];
    // Hash chains of 3-byte prefixes.
    let mut head = vec![usize::MAX; 1 << 13];
    let mut prev = vec![usize::MAX; len];
    let hash = |i: usize| (usize::from(data[i]) << 5 ^ usize::from(data[i + 1]) << 2 ^ usize::from(data[i + 2])) & 0x1FFF;
    let insert = |i: usize, head: &mut Vec<usize>, prev: &mut Vec<usize>| {
        if i + MIN_MATCH <= len {
            let h = hash(i);
            prev[i] = head[h];
            head[h] = i;
        }
    };
    let mut i = 0;
    while i < len {
        let flag_at = out.len();
        out.push(0);
        for bit in (0..8).rev() {
            if i >= len {
                break;
            }
            let (mut best, mut best_at) = (0, 0);
            if i + MIN_MATCH <= len {
                let mut c = head[hash(i)];
                let mut tries = 0;
                while c != usize::MAX && i - c <= WINDOW && tries < CHAIN {
                    let n = data[c..].iter().zip(&data[i..]).take(MAX_MATCH).take_while(|(a, b)| a == b).count();
                    if n > best {
                        (best, best_at) = (n, c);
                        if n == MAX_MATCH {
                            break;
                        }
                    }
                    c = prev[c];
                    tries += 1;
                }
            }
            if best >= MIN_MATCH {
                let back = i - best_at - 1;
                out[flag_at] |= 1 << bit;
                out.push(((best - MIN_MATCH) << 4 | back >> 8) as u8);
                out.push(back as u8);
                for k in i..i + best {
                    insert(k, &mut head, &mut prev);
                }
                i += best;
            } else {
                out.push(data[i]);
                insert(i, &mut head, &mut prev);
                i += 1;
            }
        }
    }
    while out.len() % 4 != 0 {
        out.push(0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_the_reader() {
        let mut data: Vec<u8> = (0..20_000u32).map(|i| (i * 7 / 13 % 251) as u8).collect();
        data.extend([0u8; 5000]);
        data.extend(b"abcabcabcabd");
        for d in [&data[..], &[], &[1, 2], &[5; 100]] {
            let packed = compress(d);
            let mut back = vec![0u8; d.len()];
            let n = makebook_reader_core::lz77::decode(&packed, &mut back[..]);
            assert_eq!((n, &back[..]), (d.len(), d));
        }
        assert!(compress(&[0; 76_800]).len() < 10_000);
    }
}
