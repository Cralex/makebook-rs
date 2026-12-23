"""check_book.py BOOK.gba... - consistency checks on Makebook 4.92 GBA books:
the +0x3C line->block lookup table, and the pixel width of each line."""
import sys, struct
sys.path.insert(0, __file__.rsplit('/', 1)[0])
from decode_text_lib import load_lines
for path in sys.argv[1:]:
    r = open(path, 'rb').read()
    u = lambda f: struct.unpack_from('<I', r, 0x10000 + f)[0]
    P = lambda f: u(f) - 0x08000000
    nlines, step = u(0x38), u(0x40)
    blocks = []
    b = P(0x44)
    while sum(x[1] for x in blocks) < nlines:
        blocks.append(struct.unpack_from('<IHIHB', r, b)); b += 13
    lut = P(0x3c)
    bad = []
    for i in range((nlines + step - 1) // step):
        bi = struct.unpack_from('<I', r, lut + 4 * i)[0]
        line = i * step
        if bi >= len(blocks) or blocks[bi][0] > line:
            bad.append((i, line, bi, blocks[bi][0] if bi < len(blocks) else None))
    # widths
    g = P(0x28)
    width = lambda code: r[g + (code - 0x20) * 33] & 0x1f
    lines = load_lines(r)
    wide = []
    for n, l in enumerate(lines):
        w, i = 0, 0
        while i < len(l):
            c = l[i]
            if c == 0x01: break               # command line; skip
            if c == 0x80: w += width(0x80 + l[i + 1]) if True else 0; i += 2; continue
            if c >= 0x20: w += width(c)
            i += 1
        if w > 240: wide.append((n, w))
    name = path.rsplit('/', 1)[-1]
    print(f'{name[:50]:50} lines {nlines:6} blocks {len(blocks):5} lut-bad {len(bad):3} wide {len(wide):3}')
    for x in bad[:5]: print('    lut', x)
    for x in wide[:5]: print('    wide', x, bytes(lines[x[0]])[:60])
