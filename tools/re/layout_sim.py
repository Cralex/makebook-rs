"""layout_sim.py BOOK.gba SOURCE.txt [LIMIT] - lay out the source text with candidate rules
and report where the result first differs from the book's lines (text only; markup lines skipped)."""
import sys, struct, re
sys.path.insert(0, __file__.rsplit('/', 1)[0])
from decode_text_lib import load_lines
book, srcp = sys.argv[1], sys.argv[2]
LIMIT = int(sys.argv[3]) if len(sys.argv) > 3 else 239
r = open(book, 'rb').read()
u = lambda f: struct.unpack_from('<I', r, 0x10000 + f)[0]
g = u(0x28) - 0x08000000
GW = lambda code: r[g + (code - 0x20) * 33] & 0x1f
lines = load_lines(r)
raw = open(srcp, 'rb').read()
try: src = raw.decode('utf-8-sig')
except UnicodeDecodeError: src = raw.decode('cp1252')
# map non-ASCII chars to glyph codes in order of first appearance in the book
refs = [l[i + 1] for l in lines for i in range(len(l) - 1) if l[i] == 0x80 and (i == 0 or l[i - 1] != 0x80)]
chars = [c for c in re.sub(r'~/?[a-z](\{[^}]*\})?', '', src) if ord(c) > 0x7e]
cmap = {}
for c, n in zip(chars, refs): cmap.setdefault(c, 0x80 + n)
def width(c): return GW(ord(c)) if ord(c) < 0x7f else GW(cmap.get(c, 0x80))
def render(line):  # book line -> text with ASCII + mapped chars, controls removed
    out, i = '', 0
    inv = {v: k for k, v in cmap.items()}
    while i < len(line):
        c = line[i]
        if c == 0x80: out += inv.get(0x80 + line[i + 1], '?'); i += 2
        elif c == 0x01:
            if i + 2 < len(line) and line[i + 2] == 0x03: return out   # picture strip
            i += 2
        elif c == 0x04: i += 6 if line[i + 1] == 1 else 2
        elif c >= 0x20: out += chr(c); i += 1
        else: i += 1
    return out

def layout(para, indent):
    """Greedy wrap. Returns list of line strings (with trailing spaces as Makebook stores them)."""
    out, cur, x = [], '', indent
    words = re.findall(r'[^ ]+ ?| ', para + ' ')
    for w in words:
        core = w.rstrip(' ')
        wc = sum(width(c) for c in core)
        # Indented first lines get one more pixel (Makebook off-by-one).
        if cur and x + wc > LIMIT + (1 if not out and indent else 0):
            out.append(cur); cur, x = '', 0
            if w == ' ': continue
        cur += w; x += sum(width(c) for c in w)
    if cur: out.append(cur)
    return out

# paragraphs: split on 2+ newlines; blank lines for each extra newline
src = src.replace('\r\n', '\n')
sim = []
for m in re.finditer(r'(.*?)(\n{2,}|\Z)', src, re.S):
    text, nl = m.group(1), m.group(2)
    if not text and not nl: break
    has_markup = '~' in text
    text = re.sub(r'~/?[a-z](\{[^}]*\})?', '', text).replace('\n', ' ')
    if text:
        for l in layout(text, 0 if re.match(r'~[vic]', m.group(1)) else 13):
            sim.append((l, has_markup))
    for _ in range(max(0, len(nl) - 2)): sim.append(('', False))
bk = [render(l) for l in lines]
mism = 0
for i, (a, b) in enumerate(zip(sim, bk)):
    if a[0].strip() != b.strip() and not a[1]:
        mism += 1
        if mism <= 6:
            print(f'line {i}:\n  sim:  {a[0]!r}\n  book: {b!r}\n  next book: {bk[i+1]!r}')
        if mism == 6: break
print(f'simulated {len(sim)} lines, book {len(bk)}; first mismatches shown ({mism})')
