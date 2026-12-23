"""Importable version of decode_text.py's decoder."""
import struct
def load_lines(rom):
    import importlib.util, sys, io, contextlib
    spec = importlib.util.spec_from_file_location('dt', __file__.replace('decode_text_lib.py', 'decode_text.py'))
    src = open(spec.origin).read().split('text_base, nlines, blocks')[0]
    ns = {'rom': rom, 'struct': struct, 'sys': sys}
    exec(compile(src.replace("rom = open(sys.argv[1], 'rb').read()", ''), spec.origin, 'exec'), ns)
    u32 = lambda o: struct.unpack_from('<I', rom, o)[0]
    T, B = 0x10000, 0x08000000
    base, n, b = u32(T + 0x34) - B, u32(T + 0x38), u32(T + 0x44) - B
    out = []
    while len(out) < n:
        first, count, off, size, flags = struct.unpack_from('<IHIHB', rom, b); b += 13
        raw = rom[base + off: base + off + size]
        data = ns['decompress'](raw) if flags & 1 else raw
        p = 0
        for _ in range(count):
            L = data[p]; out.append(data[p + 1:p + 1 + L]); p += 1 + L
    return out
