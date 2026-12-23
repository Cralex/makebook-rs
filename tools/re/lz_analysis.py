"""lz_analysis.py BOOK.gba [BLOCKS] - infer how Makebook encodes headers and picks LZ77 matches."""
import sys, struct, collections
src = open(__file__.replace('lz_analysis.py', 'decode_text.py')).read().split('text_base, nlines, blocks')[0]
src = src.replace("rom = open(sys.argv[1], 'rb').read()", "rom = open(__file__.replace('tools/re/lz_analysis.py','reference/makebook-4.92b/book.gba'),'rb').read()")
ns = {'__file__': __file__}; exec(src, ns)

def encode_rle(freqs):
    """Candidate: runs of >= K equal values as FF n v; 255 as FF FF."""
    out = bytearray(); i = 0
    while i < len(freqs):
        j = i
        while j < len(freqs) and freqs[j] == freqs[i] and j - i < 254: j += 1
        n = j - i
        if n >= K:
            out += bytes([0xff, n, freqs[i]]); i = j
        else:
            out += b'\xff\xff' if freqs[i] == 255 else bytes([freqs[i]]); i += 1
    return bytes(out)

def tokens(raw):
    lf, pos = ns['read_freqs'](raw, 0, 286); df, pos = ns['read_freqs'](raw, pos, 30)
    lt, dt = ns['build_tree'](lf), ns['build_tree'](df)
    bits = ns['Bits'](raw, pos); out = bytearray(); toks = []
    while True:
        s = ns['sym'](bits, lt)
        if s == 256: return lf, df, pos, toks, bytes(out)
        if s < 256: toks.append(('L', s)); out.append(s); continue
        b, e = ns['LEN_TABLE'][s - 257]; L = b + (bits.get(e) if e else 0)
        d = ns['sym'](bits, dt); b, e = ns['DIST_TABLE'][d]; D = b + (bits.get(e) if e else 0)
        toks.append(('M', L, D, len(out)))
        for _ in range(L): out.append(out[-D])

r = open(sys.argv[1], 'rb').read()
u = lambda f: struct.unpack_from('<I', r, 0x10000 + f)[0]
base, b0 = u(0x34) - 0x08000000, u(0x44) - 0x08000000
nblocks = int(sys.argv[2]) if len(sys.argv) > 2 else 20
blocks = []
for bi in range(nblocks):
    first, count, off, size, flags = struct.unpack_from('<IHIHB', r, b0 + 13 * bi)
    blocks.append(tokens(r[base + off: base + off + size]) + (r[base + off: base + off + size],))

for K in range(2, 6):
    ok = sum(encode_rle(lf) + encode_rle(df) == raw[:pos] for lf, df, pos, t, o, raw in blocks)
    print(f'RLE min run {K}: header matches {ok}/{len(blocks)}')

# LZ77 choices
stats = collections.Counter(); ex = []
for lf, df, pos, toks, out, raw in blocks:
    for t in toks:
        p = t[3] if t[0] == 'M' else None
    i = 0
    for t in toks:
        # longest match available at i within whole preceding output, and its nearest distance
        best, bestd = 0, 0
        for d in range(1, min(i, 32768) + 1):
            L = 0
            while i + L < len(out) and L < 259 and out[i + L - d] == out[i + L]: L += 1
            if L > best: best, bestd = L, d
        if t[0] == 'L':
            stats['lit, longest avail >=3' if best >= 3 else 'lit, none'] += 1
            if best >= 3 and len(ex) < 8: ex.append(('lit', i, best, bestd))
            i += 1
        else:
            L, D = t[1], t[2]
            stats['match longest' if L == best else ('match shorter' if L < best else 'match LONGER?')] += 1
            if L == best: stats['  nearest dist' if D == bestd else '  farther dist'] += 1
            if L != best and len(ex) < 16: ex.append(('match', i, L, D, 'best', best, bestd))
            i += L
print(dict(stats)); print(ex)
