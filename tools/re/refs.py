import sys, struct
d = open(sys.argv[1], 'rb').read()
lo, hi = int(sys.argv[2], 16), int(sys.argv[3], 16)
end = int(sys.argv[4], 16) if len(sys.argv) > 4 else 0x10000
hits = {}
for o in range(0, min(end, len(d)) - 3, 4):
    v = struct.unpack_from('<I', d, o)[0]
    if lo <= v < hi:
        hits.setdefault(v, []).append(o)
for v in sorted(hits):
    print(f'{v:08x} <- ' + ' '.join(f'{o:05x}' for o in hits[v]))
