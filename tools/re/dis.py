"""dis.py ROM START END [arm|thumb] - disassemble a GBA ROM range, annotating PC-relative literal loads."""
import sys, struct, re
import capstone as cs
d = open(sys.argv[1], 'rb').read()
start, end = int(sys.argv[2], 16), int(sys.argv[3], 16)
mode = cs.CS_MODE_ARM if len(sys.argv) > 4 and sys.argv[4] == 'arm' else cs.CS_MODE_THUMB
md = cs.Cs(cs.CS_ARCH_ARM, mode)
base = 0x08000000
off = start
while off < end:
    got = False
    for i in md.disasm(d[off:end], base + off):
        got = True
        note = ''
        m = re.match(r'ldr\s+\w+, \[pc, #(-?0x[0-9a-f]+|-?\d+)\]', i.mnemonic + ' ' + i.op_str)
        if m:
            pc = (i.address + (4 if mode == cs.CS_MODE_THUMB else 8)) & ~3
            a = pc + int(m.group(1), 0) - base
            if 0 <= a < len(d) - 3:
                note = f'   ; ={struct.unpack_from("<I", d, a)[0]:#010x}'
        print(f'{i.address - base:05x}: {i.bytes.hex():<8} {i.mnemonic:<7} {i.op_str}{note}')
        off = i.address - base + i.size
    if not got or off < end:
        print(f'{off:05x}: .word? {d[off:off+2].hex()}'); off += 2
