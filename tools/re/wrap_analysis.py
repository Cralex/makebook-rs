"""wrap_analysis.py BOOK.gba... - infer the line-wrapping width from wrapped lines."""
import sys, struct, re
sys.path.insert(0, __file__.rsplit('/', 1)[0])
from decode_text_lib import load_lines
def glyphs(line):
    """Split a stored line into units: (code, bytes)."""
    out, i = [], 0
    while i < len(line):
        c = line[i]
        if c == 0x80: out.append((0x80 + line[i + 1],)); i += 2
        elif c == 0x01:
            if i + 2 < len(line) and line[i + 2] == 0x03: return None   # picture strip
            out.append(('X', line[i + 1])); i += 2                       # move pen to x
        elif c == 0x04:
            n = 6 if line[i + 1] == 1 else 2; i += n
        elif c >= 0x20: out.append((c,)); i += 1
        else: return None
    return out
for path in sys.argv[1:]:
    r = open(path, 'rb').read()
    u = lambda f: struct.unpack_from('<I', r, 0x10000 + f)[0]
    g = u(0x28) - 0x08000000
    W = lambda c: r[g + (c - 0x20) * 33] & 0x1f
    lines = load_lines(r)
    maxw, minnext, ex_max, ex_min = 0, 10**9, None, None
    trailing = {'space': 0, 'nospace': 0}
    for a, b in zip(lines, lines[1:]):
        ga, gb = glyphs(a), glyphs(b)
        if not ga or not gb or any(c[0] == 'X' for c in gb): continue  # next line starts a paragraph
        x0 = ga[0][1] if ga[0][0] == 'X' else 0
        wa = x0 + sum(W(c[0]) for c in ga if c[0] != 'X')
        trailing['space' if ga[-1] == (0x20,) else 'nospace'] += 1
        core = wa - (W(0x20) if ga[-1] == (0x20,) else 0)
        word = []
        for c in gb:
            if c == (0x20,): break
            word.append(c)
        wnext = core + W(0x20) + sum(W(c[0]) for c in word)
        if core > maxw: maxw, ex_max = core, bytes(a)
        if wnext < minnext: minnext, ex_min = wnext, (bytes(a), bytes(b)[:20])
    print(f'{path.rsplit("/",1)[-1][:40]:40} height {u(0x08)} space {W(0x20)}: max line {maxw}, min line+next word {minnext}  {trailing}')
