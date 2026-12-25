"""Writes the long route cases into conformance/routes/.

    python3 conformance/long_case.py

many-small-tables.mon is a monster of about a million bytes whose `scalar_key_sorted_tables` holds
125,000 tables with no field set, the smallest item a FlatBuffer has: 4 bytes and the 4 of its place
in the vector.

many-small-tables.bfbs is upstream's monster_test.bfbs, unchanged at its end, under a new head that
adds 135,000 tables without fields, a table of 135,000 fields and a union of 135,000 variants. Each
of the three refers to one item over and over, 4 bytes a time, as the format allows; so a monster is a
monster of this schema too, the first case included.

many-fields-one-union.bfbs adds a table of 125,000 fields that all name one union of 125,000 variants:
a reader that lists a union's variants for every field asks for 15,625,000,000 entries.

A verifier or reader that keeps stack for every item fails on them. Google's Rust runtime gives the
answers (conformance/judge). Written by hand from the format, so that neither library made the files
it is tried on.
"""
import pathlib
import struct

ROUTES = pathlib.Path(__file__).parent / 'routes'
TABLES, REPEATS, FIELDS = 125_000, 135_000, 125_000
NAME, SORTED = 3, 50    # field ids in monster_test.fbs: the required name, the vector of Stat
# reflection.fbs: BaseType's values, and Monster's place among monster_test.bfbs's objects.
UTYPE, INT, OBJ, UNION, MONSTER = 1, 7, 15, 16, 1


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


class Table:
    """A table whose fields are each 4 bytes: {id: a number, or the name of the piece it refers to}."""

    def __init__(self, fields):
        self.fields, self.slots = fields, max(fields) + 1
        self.vtable = (4 + 2 * self.slots + 3) // 4 * 4         # its vtable stands before it
        self.size = self.vtable + 4 + 4 * len(fields)

    def bytes(self, at, where):
        slots, body = [0] * self.slots, b''
        table = at + self.vtable
        for i, (field, value) in enumerate(self.fields.items()):
            slots[field] = 4 + 4 * i
            body += struct.pack('<I', where[value] - (table + 4 + 4 * i) if isinstance(value, str) else value)
        vtable = struct.pack(f'<{2 + self.slots}H', 4 + 2 * self.slots, 4 + len(body), *slots)
        return vtable.ljust(self.vtable, b'\0') + struct.pack('<i', self.vtable) + body


class Vector:
    """A vector of offsets to the named pieces, or to positions in the old file (numbers)."""

    def __init__(self, items):
        self.items, self.vtable, self.size = items, 0, 4 + 4 * len(items)

    def bytes(self, at, where):
        to = (where[x] if isinstance(x, str) else where['old'] + x for x in self.items)
        return struct.pack('<I', len(self.items)) + b''.join(
            struct.pack('<I', t - (at + 4 + 4 * i)) for i, t in enumerate(to))


class Text:
    def __init__(self, text):
        self.raw = struct.pack('<I', len(text)) + text + b'\0'
        self.raw += bytes(-len(self.raw) % 4)
        self.vtable, self.size = 0, len(self.raw)

    def bytes(self, at, where):
        return self.raw


def targets(b, field):
    """Where the items of the root table's vector `field` stand in the file `b`."""
    def u(form, at):
        return struct.unpack_from('<' + form, b, at)[0]
    root = u('I', 0)
    at = root + u('H', root - u('i', root) + 4 + 2 * field)
    at += u('I', at)
    return [p + u('I', p) for p in range(at + 4, at + 4 + 4 * u('I', at), 4)]


def schema(old, tables, field, n):
    """`old` with `tables` more tables, one of `n` fields, all `field`, and a union of `n` variants."""
    objects, enums = targets(old, 0), targets(old, 1)
    pieces = {   # reflection.fbs's field ids; every offset leads forward
        'schema': Table({0: 'objects', 1: 'enums', 4: 'monster'}),
        'objects': Vector([*objects, *['small'] * tables, 'wide', 'chooser']),
        'enums': Vector([*enums, 'choices']),
        'wide': Table({0: 'wide-name', 1: 'many-fields'}),
        'many-fields': Vector([field] * n),
        'chooser': Table({0: 'chooser-name', 1: 'one-field'}),
        'one-field': Vector(['choice']),
        'choice': Table({0: 'item-name', 1: 'choice-type'}),
        'choices': Table({0: 'choices-name', 1: 'many-values', 2: 1, 3: 'tag-type'}),
        'many-values': Vector(['value'] * n),
        'value': Table({0: 'item-name', 3: 'monster-type'}),
        'field': Table({0: 'item-name', 1: 'int-type'}),
        'small': Table({0: 'small-name', 1: 'no-fields'}),
        'no-fields': Vector([]),
        'int-type': Table({0: INT}),
        'tag-type': Table({0: UTYPE}),
        'monster-type': Table({0: OBJ, 2: MONSTER}),
        'choice-type': Table({0: UNION, 2: len(enums)}),
        'small-name': Text(b'Small'), 'wide-name': Text(b'Wide'), 'chooser-name': Text(b'Chooser'),
        'choices-name': Text(b'Choices'), 'item-name': Text(b'x'),
    }
    where, start, at = {}, {}, 8
    for name, piece in pieces.items():
        start[name], where[name] = at, at + piece.vtable
        at += piece.size
    where['old'] = (at + 7) // 8 * 8                            # its 8-byte values stay aligned
    where['monster'] = where['old'] + objects[MONSTER]
    out = struct.pack('<I4s', where['schema'], b'BFBS')
    out += b''.join(piece.bytes(start[name], where) for name, piece in pieces.items())
    return out.ljust(where['old'], b'\0') + old


if __name__ == '__main__':
    monster = (ROUTES / 'monster_test.bfbs').read_bytes()
    for name, made in {'many-small-tables.mon': buffer(TABLES),
                       'many-small-tables.bfbs': schema(monster, REPEATS, 'field', REPEATS),
                       'many-fields-one-union.bfbs': schema(monster, 0, 'choice', FIELDS)}.items():
        (ROUTES / name).write_bytes(made)
        print(name, len(made), 'bytes')
