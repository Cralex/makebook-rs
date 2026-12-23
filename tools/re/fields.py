"""Map config-table fields (base 0x08010000) to the code that reads them.
Tracks registers loaded with 0x0801xxxx literals within a function, then
records [reg, #imm] accesses and adds #imm to those registers."""
import sys, struct, re, collections
import capstone as cs
d = open(sys.argv[1], 'rb').read()
md = cs.Cs(cs.CS_ARCH_ARM, cs.CS_MODE_THUMB); md.detail = False
B = 0x08000000; T = 0x08010000
uses = collections.defaultdict(set)
# find function starts: "push {...lr}" instructions
regs = {}
off = 0x100
code_end = int(sys.argv[2], 16)
while off < code_end:
    ins = next(md.disasm(d[off:off+4], B + off), None)
    if ins is None:
        off += 2; regs = {}; continue
    s = ins.mnemonic + ' ' + ins.op_str
    if ins.mnemonic == 'push' and 'lr' in ins.op_str:
        regs = {}; func = off
    m = re.match(r'ldr (r\d), \[pc, #(0x[0-9a-f]+|\d+)\]', s)
    if m:
        a = ((ins.address + 4) & ~3) + int(m.group(2), 0) - B
        v = struct.unpack_from('<I', d, a)[0] if a < len(d) - 3 else 0
        if T <= v < T + 0x100:
            regs[m.group(1)] = v - T
            if v != T: uses[v - T].add(off)
        else:
            regs.pop(m.group(1), None)
    else:
        m = re.match(r'(ldr|str|ldrh|strh|ldrb|strb) (r\d), \[(r\d), #(0x[0-9a-f]+|\d+)\]', s)
        if m and m.group(3) in regs:
            uses[regs[m.group(3)] + int(m.group(4), 0)].add(off)
        m2 = re.match(r'adds (r\d), #(0x[0-9a-f]+|\d+)$', s)
        if m2 and m2.group(1) in regs:
            regs[m2.group(1)] += int(m2.group(2), 0)
        elif ins.op_str.split(',')[0] in regs and not (m and m.group(1).startswith('str')) and ins.mnemonic not in ('cmp', 'tst', 'str', 'strh', 'strb', 'push', 'b', 'bl', 'bx'):
            regs.pop(ins.op_str.split(',')[0], None)
    off += ins.size
for f in sorted(uses):
    print(f'+{f:#05x}: ' + ' '.join(f'{o:05x}' for o in sorted(uses[f])))
