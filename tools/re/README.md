# Reverse-engineering helpers

Small Python scripts used to work out the Makebook 4.92 formats from the
original files (which are not in this repository). They need
[Capstone](https://www.capstone-engine.org/):

```sh
python3 -m venv .venv && .venv/bin/pip install capstone
```

- `refs.py ROM LO HI [END]`: list 32-bit words in `ROM[0:END]` whose value
  falls in `[LO, HI)`, typically literal-pool references to an address range.
- `dis.py ROM START END [arm|thumb]`: disassemble a range of a GBA ROM
  (offsets in hex), annotating PC-relative literal loads with their values.
- `fields.py ROM CODE_END`: list which code reads each field of the
  `0x08010000` configuration table.
