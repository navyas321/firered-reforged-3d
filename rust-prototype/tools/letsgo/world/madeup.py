"""Made-up files in the shape of Let's Go's, for the tests: a FlatBuffers writer, a pack, the name tables, collision and placement files.
Nothing here comes from a game."""
import os
import struct


class F(float):
    """A field stored as a 4-byte float."""


class U32(int):
    pass


class U64(int):
    pass


class Bytes(bytes):
    """A vector of bytes."""


class Floats(tuple):
    """Floats written inside the table."""


class U16s(list):
    """A vector of 2-byte numbers."""


def buffer(root):
    """The bytes of a file whose root table is `root`: {field number: F, U32, U64, str, Bytes, U16s, dict (a table) or list of dicts}."""
    out = bytearray(4)

    def pad(n):
        out.extend(bytes(-len(out) % n))

    def table(fields):
        count = max(fields, default=-1) + 1
        offs, size = [0] * count, 4
        for k in sorted(fields):
            offs[k] = size
            size += 8 if isinstance(fields[k], U64) else 4 * len(fields[k]) if isinstance(fields[k], Floats) else 4
        pad(4)
        if (len(out) + 4 + 2 * count) % 4:
            out.extend(bytes(2))
        vtable = len(out)
        out.extend(struct.pack('<%dH' % (2 + count), 4 + 2 * count, size, *offs))
        pad(4)
        start = len(out)
        out.extend(bytes(size))
        struct.pack_into('<i', out, start, start - vtable)
        for k in sorted(fields):
            v, at = fields[k], start + offs[k]
            if isinstance(v, Floats):
                struct.pack_into('<%df' % len(v), out, at, *v)
            elif isinstance(v, F):
                struct.pack_into('<f', out, at, v)
            elif isinstance(v, U64):
                struct.pack_into('<Q', out, at, v)
            elif isinstance(v, U32):
                struct.pack_into('<I', out, at, v)
            else:
                struct.pack_into('<I', out, at, value(v) - at)
        return start

    def value(v):
        if isinstance(v, dict):
            return table(v)
        pad(4)
        start = len(out)
        if isinstance(v, str):
            out.extend(struct.pack('<I', len(v)) + v.encode('latin-1') + b'\0')
        elif isinstance(v, Bytes):
            out.extend(struct.pack('<I', len(v)) + v)
        elif isinstance(v, U16s):
            out.extend(struct.pack('<I%dH' % len(v), len(v), *v))
        else:
            out.extend(struct.pack('<I', len(v)) + bytes(4 * len(v)))
            for i, t in enumerate(v):
                at = start + 4 + 4 * i
                struct.pack_into('<I', out, at, table(t) - at)
        return start

    struct.pack_into('<I', out, 0, table(root))
    return bytes(out)


def pack(files, names=()):
    """A GFLXPACK holding `files` (bytes), not compressed; `names` their file names, for a pack that is read by name."""
    n = len(files)
    hash_off = 48
    info_off = hash_off + 8 * n
    folder_off = info_off + 24 * n
    folder = struct.pack('<QII', 0, len(names), 0) + b''.join(struct.pack('<QII', code(name), i, 0) for i, name in enumerate(names))
    off = folder_off + len(folder)
    head = b'GFLXPACK' + struct.pack('<IIIIQQQ', 0, 0, n, 1, info_off, hash_off, folder_off)
    infos, body = b'', b''
    for f in files:
        infos += struct.pack('<HHIIIQ', 0, 0, len(f), len(f), 0, off + len(body))
        body += f
    return head + bytes(8 * n) + infos + folder + body


def quad(x0, z0, x1, z1, y=0.0):
    """The two triangles of a flat rectangle at height y, in units."""
    return [[(x0, y, z0), (x1, y, z0), (x1, y, z1)], [(x0, y, z0), (x1, y, z1), (x0, y, z1)]]


def collision(meshes):
    """A collision file of [(kind name, [triangle of 3 (x, y, z)])]."""
    names = sorted({k for k, _ in meshes})
    out = []
    for kind, tris in meshes:
        points = [p for t in tris for p in t]
        out.append({0: [{0: U32(names.index(kind)), 1: U16s(range(len(points)))}], 1: [{}],
                    2: Bytes(b''.join(struct.pack('<3f', *p) for p in points))})
    return buffer({0: [{0: n} for n in names], 2: out})


def place(x, z, y=0.0, yaw=0.0):
    out = {6: F(1), 7: F(1), 8: F(1)}
    for k, v in ((0, x), (1, y), (2, z), (4, yaw)):
        if v:
            out[k] = F(v)
    return out


def warp(x, z, to, arrive, size=(100.0, 50.0), face=0.0, strings=()):
    """A row of placement list 4; `to` is a zone's name; `strings` the files the row names (a door's leaf)."""
    w = {0: place(x, z), 1: U64(code(to)), 2: F(arrive[0]), 4: F(arrive[1]), 7: {6: F(size[0]), 7: F(100), 8: F(size[1])}}
    if face:
        w[5] = F(face)
    for i, text in enumerate(strings):
        w[11 + i] = text
    return {0: w}


def row(x, z, strings=(), y=0.0, yaw=0.0, depth=1, **shape):
    """A row of a placement list: its transform `depth` tables down the first fields. `width`/`depth_` make a step box (list 14) or,
    with `spot`, an A spot (list 17)."""
    holder = {0: place(x, z, y, yaw)}
    for i, text in enumerate(strings):
        holder[11 + i] = text
    if 'box' in shape:
        holder[2] = {6: F(shape['box'][0]), 7: F(100), 8: F(shape['box'][1])}
    if 'spot' in shape:
        holder[2] = {4: F(shape.get('turn', 0))} if shape.get('turn') else {10: U32(0)}
        holder[4], holder[6] = F(shape['spot'][0]), F(shape['spot'][1])
    for _ in range(depth):
        holder = {0: holder}
    return holder


def lights(root):
    """The three light sets: white, one direction, the shadow straight down."""
    for name in ('default', 'dungeon', 'room'):
        folder = os.path.join(root, 'bin', 'field', 'draw_env', name)
        os.makedirs(folder, exist_ok=True)
        light = buffer({3: F(1), 5: Floats((1, 1, 1)), 6: Floats((0, -1, 0))})
        for file in ['EnvShadowLight'] + ['Env%sLight%d' % (k, i) for k in ('Amb', 'Dir') for i in range(4)]:
            with open(os.path.join(folder, file + '.gfblt'), 'wb') as f:
                f.write(light)


def code(name):
    import gfpak
    return gfpak.fnv1a64(name)


def romfs(root, zones, shared=()):
    """Writes a made-up Let's Go folder. `zones`: {name: dict(folder, box=(x0, z0, x1, z1), room=bool, lists={number: [rows]},
    floor=[meshes], walls=[meshes])}; `shared`: {file name: bytes} of the placed objects' pack."""
    def write(data, *parts):
        path = os.path.join(root, 'bin', *parts)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, 'wb') as f:
            f.write(data)

    table = bytes(8) + b''.join(struct.pack('<QH', code(n), len(n) + 1) + n.encode() + b'\0' for n in zones)
    write(table, 'field', 'param', 'placement', 'table', 'ZoneNameHashTable.tbl')
    records = []
    for name, z in zones.items():
        record = {0: {1: U64(code(name))}}
        record.update(z.get('lists', {}))
        records.append(record)
        write(collision([('col_zone', quad(*z['box']))]), 'field', 'model', z['folder'], name + '_00_zone.gfbcol')
        if not z.get('room'):
            meshes = [collision(z[part]) for part in ('floor', 'walls') if z.get(part)]
            write(pack(meshes), 'archive', 'field', z['folder'], name + '_00.gfpak')
        else:
            for part, key in (('_floor', 'floor'), ('_wall', 'walls')):
                if z.get(key):
                    write(collision(z[key]), 'field', 'model', z['folder'], name + '_00' + part + '.gfbcol')
    shared = dict(shared)
    write(pack(list(shared.values()), list(shared)), 'archive', 'field', 'buildmodel.gfpak')
    write(pack([buffer({0: records})]), 'archive', 'field', 'placement.gfpak')
    return root
