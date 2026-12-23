"""glyph_map.py BOOK.gba SOURCE.txt - pair non-ASCII source characters with the book's 80 nn glyph references, in order."""
import sys, re, subprocess, collections
out = subprocess.run(['../../target/release/makebook', 'book', 'text', sys.argv[1]], capture_output=True, text=True, check=True).stdout
refs = [int(m, 16) for l in out.splitlines() for m in re.findall(r'\{80\}\{([0-9a-f]{2})\}', l[6:])]
raw = open(sys.argv[2], 'rb').read()
try: s = raw.decode('utf-8-sig')
except UnicodeDecodeError: s = raw.decode('cp1252')
s = re.sub(r'~/?[a-z](\{[^}]*\})?', '', s)
chars = [c for c in s if ord(c) > 0x7e]
print(f'{len(chars)} non-ASCII source chars, {len(refs)} glyph refs')
pairs = collections.Counter(zip(chars, refs))
by_char = collections.defaultdict(list)
for (c, r), n in pairs.items(): by_char[c].append((r, n))
for c, rs in sorted(by_char.items(), key=lambda x: -sum(n for _, n in x[1])):
    print(f'U+{ord(c):04X} {c!r:6} ->', ', '.join(f'glyph {r:#04x} x{n}' for r, n in sorted(rs, key=lambda x: -x[1])))
