"""Writes the long route case, conformance/routes/many-small-tables.mon.

    python3 conformance/long_case.py

A monster of about a million bytes whose `scalar_key_sorted_tables` holds 125,000 tables with no
field set, the smallest item a FlatBuffer has: 4 bytes and the 4 of its place in the vector. A
verifier or reader that keeps stack for every item fails on it. Google's Rust runtime gives the
answer (conformance/judge, section s5-long). Written by hand from the format, so that neither
library made the file it is tried on.
"""
import pathlib
import struct

TABLES = 125_000
NAME, SORTED = 3, 50    # field ids in monster_test.fbs: the required name, the vector of Stat


def buffer(n):
    slots = [0] * (SORTED + 1)
    slots[NAME], slots[SORTED] = 4, 8                           # from the root table's start
    vtable = struct.pack(f'<{2 + len(slots)}H', 4 + 2 * len(slots), 12, *slots)
    vtable += bytes(-len(vtable) % 4)
    root = 8 + len(vtable)
    name, empty = root + 12, root + 20                          # the string, the tables' one vtable
    vector = empty + 4
    first = vector + 4 + 4 * n
    head = struct.pack('<I4s', root, b'MONS') + vtable
    head += struct.pack('<iII', root - 8, name - (root + 4), vector - (root + 8))
    head += struct.pack('<I2sxx', 1, b'm\0') + struct.pack('<HH', 4, 4) + struct.pack('<I', n)
    places = b''.join(struct.pack('<I', first + 4 * i - (vector + 4 + 4 * i)) for i in range(n))
    tables = b''.join(struct.pack('<i', first + 4 * i - empty) for i in range(n))
    return head + places + tables


if __name__ == '__main__':
    out = pathlib.Path(__file__).parent / 'routes' / 'many-small-tables.mon'
    out.write_bytes(buffer(TABLES))
    print(out, out.stat().st_size, 'bytes')
