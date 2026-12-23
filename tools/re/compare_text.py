"""compare_text.py BOOK.gba SOURCE.txt - word-level diff of a book's text against its source (ASCII words only)."""
import sys, re, difflib, subprocess
book, src = sys.argv[1], sys.argv[2]
out = subprocess.run([sys.argv[3] if len(sys.argv) > 3 else '../../target/release/makebook', 'book', 'text', book],
                     capture_output=True, text=True, check=True).stdout
lines = []
for l in out.splitlines():
    t = l[6:]
    t = re.sub(r'\{01\}(\{0d\}|.\{03\}(\{[0-9a-f]{2}\}|.){3}|\{00\}\{03\}(\{[0-9a-f]{2}\}|.){3})', ' ', t)  # commands seen so far
    t = re.sub(r'\{80\}\{[0-9a-f]{2}\}', '\u2022', t)                    # glyph refs
    t = re.sub(r'\{[0-9a-f]{2}\}', '\u2022', t)
    lines.append(t if t.endswith(' ') or not t else t + ' ')
bw = ''.join(lines).split()
raw = open(src, 'rb').read()
try:
    s = raw.decode('utf-8-sig'); enc = 'utf-8'
except UnicodeDecodeError:
    s = raw.decode('cp1252'); enc = 'cp1252'
s = re.sub(r'~/?[a-z](\{[^}]*\})?', ' ', s)
sw = [re.sub(r'[^\x20-\x7e]', '\u2022', w) for w in s.split()]
print(f'source {enc}: {len(sw)} words; book: {len(bw)} words', file=sys.stderr)
norm = lambda ws: [x for x in (re.sub(r'[^A-Za-z0-9]', '', w) for w in ws) if x]
sw, bw = norm(sw), norm(bw)
sm = difflib.SequenceMatcher(None, sw, bw, autojunk=False)
n = 0
for op, a1, a2, b1, b2 in sm.get_opcodes():
    if op == 'equal': continue
    n += 1
    if n <= int(sys.argv[4]) if len(sys.argv) > 4 else 40:
        ctx = ' '.join(sw[max(0, a1 - 6):a1])
        print(f'[{op} @word {a1}] ...{ctx} | src: {" ".join(sw[a1:a2])!r} | book: {" ".join(bw[b1:b2])!r}')
print(f'{n} differences', file=sys.stderr)
