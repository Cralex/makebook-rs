"""decode_text.py BOOK.gba [TEMPLATE_TABLES_FROM=BOOK] - extract the text lines of a Makebook 4.92 GBA book."""
import sys, struct

rom = open(sys.argv[1], 'rb').read()
B = 0x08000000
u32 = lambda o: struct.unpack_from('<I', rom, o)[0]
T = 0x10000
LEN_TABLE = [struct.unpack_from('<II', rom, 0x80f4 + 8 * i) for i in range(29)]
DIST_TABLE = [struct.unpack_from('<II', rom, 0x81dc + 8 * i) for i in range(30)]

def read_freqs(data, pos, n):
    out = []
    while len(out) < n:
        b = data[pos]; pos += 1
        if b != 0xff:
            out.append(b)
        else:
            cnt = data[pos]; pos += 1
            if cnt == 0xff:
                out.append(0xff)
            else:
                v = data[pos]; pos += 1
                out.extend([v] * cnt)
    return out[:n], pos

def build_tree(freqs):
    """Replicates the engine's tree builder (0x3830), quirks included."""
    n = len(freqs)
    w = list(freqs) + [0] * n + [0xffff]
    sentinel = len(w) - 1
    kids = {}
    nxt = n
    while True:
        lo1 = lo2 = sentinel          # r5, r4
        for i in range(nxt):
            if w[i] == 0: continue
            if w[i] < w[lo1]: lo1 = i
            elif w[i] < w[lo2]: lo2 = i
        if lo2 == sentinel:
            return nxt - 1, kids, n
        w[nxt] = w[lo1] + w[lo2]; w[lo1] = w[lo2] = 0
        kids[nxt] = (lo1, lo2)
        nxt += 1

class Bits:
    def __init__(s, data, pos): s.d, s.p, s.buf, s.cnt = data, pos, 0, 0
    def get(s, n):
        while s.cnt < n:
            s.buf |= (s.d[s.p] if s.p < len(s.d) else 0) << (24 - s.cnt); s.p += 1; s.cnt += 8
        v = s.buf >> (32 - n) & ((1 << n) - 1); s.buf = (s.buf << n) & 0xffffffff; s.cnt -= n
        return v

def sym(bits, tree):
    root, kids, n = tree
    node = root
    while node >= n:
        node = kids[node][1] if bits.get(1) else kids[node][0]
    return node

def decompress(data):
    lf, pos = read_freqs(data, 0, 286)
    df, pos = read_freqs(data, pos, 30)
    lt, dt = build_tree(lf), build_tree(df)
    bits, out = Bits(data, pos), bytearray()
    while True:
        s = sym(bits, lt)
        if s == 256: return bytes(out)
        if s < 256: out.append(s); continue
        base, extra = LEN_TABLE[s - 257]
        length = base + (bits.get(extra) if extra else 0)
        dbase, dextra = DIST_TABLE[sym(bits, dt)]
        dist = dbase + (bits.get(dextra) if dextra else 0)
        for _ in range(length): out.append(out[-dist])

text_base, nlines, blocks = u32(T + 0x34) - B, u32(T + 0x38), u32(T + 0x44) - B
line = 0; b = blocks
while line < nlines:
    first, count, off, size, flags = struct.unpack_from('<IHIHB', rom, b); b += 13
    raw = rom[text_base + off: text_base + off + size]
    data = decompress(raw) if flags & 1 else raw
    p = 0
    for _ in range(count):
        L = data[p]; print(f'{line:4d} {data[p+1:p+1+L]!r}'); p += 1 + L; line += 1
