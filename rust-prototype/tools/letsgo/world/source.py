"""Let's Go's own files, read into plain records: the zones' names, boxes, places in the files and warps. `romfs` is the folder the
player's Let's Go files lie in."""
import glob
import os
import struct

import cave_arrival as ca
import gfpak

from . import gfbcol
from .zones import WorldError


def zone_names(romfs):
    """{fnv1a64 of a zone's name: the name} from the placement table's list of zones."""
    b = open(os.path.join(romfs, 'bin', 'field', 'param', 'placement', 'table', 'ZoneNameHashTable.tbl'), 'rb').read()
    out, o = {}, 8
    while o + 10 <= len(b):
        h, n = struct.unpack_from('<QH', b, o)
        out[h] = b[o + 10:o + 10 + n - 1].decode('latin-1')
        o += 10 + n
    return out


def locate(romfs, zone):
    """(folder, source) of a zone: `source` is {"pack": "<area>/<model>"} for a zone of an area, {"room": "<folder>/<model>"} for a room."""
    found = glob.glob(os.path.join(glob.escape(romfs), 'bin', 'field', 'model', '*', zone + '_00_zone.gfbcol'))
    if len(found) != 1:
        raise WorldError('%s: %d zone boxes in the files' % (zone, len(found)))
    folder, model = os.path.basename(os.path.dirname(found[0])), zone + '_00'
    pack = os.path.exists(os.path.join(romfs, 'bin', 'archive', 'field', folder, model + '.gfpak'))
    return folder, {('pack' if pack else 'room'): folder + '/' + model}


def box(romfs, zone, folder):
    """(x0, z0, x1, z1) in units: the ground outline of the zone's box."""
    path = os.path.join(romfs, 'bin', 'field', 'model', folder, zone + '_00_zone.gfbcol')
    meshes = gfbcol.load(open(path, 'rb').read())
    if not meshes:
        raise WorldError('%s: its zone box does not read' % zone)
    xs = [float(v) for _, t in meshes for v in t[:, :, 0].ravel()]
    zs = [float(v) for _, t in meshes for v in t[:, :, 2].ravel()]
    return min(xs), min(zs), max(xs), max(zs)


def records(romfs):
    """(zone name, its bytes, its record {list number: offset}) for every zone of the placement file."""
    names = zone_names(romfs)
    for _, b in gfpak.read(os.path.join(romfs, 'bin', 'archive', 'field', 'placement.gfpak')):
        try:
            zones = ca._vec(b, ca._tab(b, ca._u32(b, 0))[0])
        except (KeyError, struct.error, IndexError):
            continue                                        # the pack holds other files too
        for z in zones:
            try:
                record = ca._tab(b, z)
                name = names[ca._q(b, ca._tab(b, ca._ref(b, record[0])), 1)]
            except (KeyError, struct.error, IndexError):
                continue
            yield name, b, record


def _child(b, t, k):
    return ca._tab(b, ca._ref(b, t[k]))


def transform(b, t):
    """A row's place: dict(at=(x, y, z), yaw=degrees, scale=(x, y, z)); a field the file leaves out is 0."""
    return dict(at=(ca._f(b, t, 0), ca._f(b, t, 1), ca._f(b, t, 2)), yaw=ca._f(b, t, 4),
                scale=(ca._f(b, t, 6), ca._f(b, t, 7), ca._f(b, t, 8)))


def warps(romfs, lists=None):
    """{zone: [dict(at=(x, z), size=(x, z), yaw, to, arrive=(x, z), face)]}: each zone's warps (placement list 4) in the file's order,
    units of the zone's own area frame; `to` is None for a destination no table names."""
    names = zone_names(romfs)
    out = {}
    for name, b, record in (lists if lists is not None else records(romfs)):
        rows = out.setdefault(name, [])
        for row in (ca._vec(b, record[4]) if 4 in record else []):
            w = _child(b, ca._tab(b, row), 0)
            here = transform(b, _child(b, w, 0))
            shape = _child(b, w, 7) if 7 in w else {}
            rows.append(dict(at=(here['at'][0], here['at'][2]), yaw=here['yaw'] + ca._f(b, shape, 4), size=(ca._f(b, shape, 6), ca._f(b, shape, 8)),
                             to=names.get(ca._q(b, w, 1)), arrive=(ca._f(b, w, 2), ca._f(b, w, 4)), face=ca._f(b, w, 5)))
    return out


def _is_table(b, o):
    if o < 4 or o + 4 > len(b) or o % 4:
        return False
    vt = o - struct.unpack_from('<i', b, o)[0]
    if vt < 0 or vt + 4 > len(b) or vt % 2:
        return False
    size, data = struct.unpack_from('<HH', b, vt)
    return (4 <= size <= 64 and size % 2 == 0 and 4 <= data <= 256 and vt + size <= len(b)
            and all(struct.unpack_from('<H', b, vt + 4 + 2 * k)[0] < data for k in range((size - 4) // 2)))


def _strings(b, t, depth=0):
    """The strings a row holds, in the order met."""
    out = []
    if depth > 4 or not _is_table(b, t):
        return out
    for _, at in sorted(ca._tab(b, t).items()):
        if at + 4 > len(b):
            continue
        v = ca._u32(b, at)
        q = at + v
        if not 0 < v < len(b) or q + 4 > len(b):
            continue
        if _is_table(b, q):
            out += _strings(b, q, depth + 1)
            continue
        n = ca._u32(b, q)
        s = b[q + 4:q + 4 + n]
        if 2 < n < 200 and len(s) == n and all(32 <= c < 127 for c in s):
            out.append(s.decode())
    return out


def _is_place(b, t):
    """A transform: three scales in fields 6 to 8."""
    f = ca._tab(b, t)
    return all(k in f and 0.001 < abs(ca._f(b, f, k)) < 1000 for k in (6, 7, 8))


def _placed(b, row):
    """(the table that holds the row's transform in its field 0, the transform), going down the row's first fields; None."""
    t = row
    for _ in range(4):
        f = ca._tab(b, t)
        if 0 not in f:
            return None
        u = ca._ref(b, f[0])
        if not _is_table(b, u):
            return None
        if _is_place(b, u):
            return f, ca._tab(b, u)
        t = u
    return None


def rows(b, record, number):
    """The rows of one list of a zone's record, in the file's order: None for a row with no place, else dict(at=(x, y, z), yaw, scale,
    strings, size=(x, z) or None, turn (the shape's own)). The list number says where a row keeps its shape."""
    out = []
    for row in (ca._vec(b, record[number]) if number in record else []):
        found = _placed(b, row) if _is_table(b, row) else None
        if found is None:
            out.append(None)
            continue
        holder, place = found
        here = transform(b, place)
        here['strings'] = _strings(b, row)
        here['size'], here['turn'] = None, 0.0
        if number in (14, 17) and 2 in holder:
            shape = _child(b, holder, 2)
            x, z = (4, 6) if number == 17 else (6, 8)         # list 17 keeps width and depth in the row's own fields
            where = holder if number == 17 else shape
            here['size'] = (ca._f(b, where, x), ca._f(b, where, z))
            here['turn'] = ca._f(b, shape, 4)
        out.append(here)
    return out


def buildmodel(romfs):
    """{a placed object's file name: its bytes} is read by name: returns get(name) -> bytes, or None."""
    path = os.path.join(romfs, 'bin', 'archive', 'field', 'buildmodel.gfpak')
    if not os.path.exists(path):
        return lambda name: None
    files, names = gfpak.read(path), gfpak.name_hashes(path)

    def get(name):
        i = names.get(gfpak.fnv1a64(name))
        return None if i is None else files[i][1]
    return get


def collision(romfs, zone, where):
    """(floor, walls): the zone's collision, each [(kind name, triangles)]. `where` is locate()'s source."""
    meshes = []
    if 'pack' in where:
        for _, b in gfpak.read(os.path.join(romfs, 'bin', 'archive', 'field', *(where['pack'] + '.gfpak').split('/'))):
            found = gfbcol.load(b) if len(b) < 400000 else None
            if found and any(k.startswith('col') for k, _ in found):
                meshes += found
    else:
        base = os.path.join(romfs, 'bin', 'field', 'model', *where['room'].split('/'))
        for part in ('_floor', '_wall'):
            if os.path.exists(base + part + '.gfbcol'):
                meshes += gfbcol.load(open(base + part + '.gfbcol', 'rb').read()) or []
    walls = ('col_wall', 'col_sky', 'col_water', 'col_jump', 'col_safety', 'col_sekichiku', 'col_zone')
    floor, wall = [m for m in meshes if m[0] not in walls], [m for m in meshes if m[0] in walls]
    if not floor:
        raise WorldError('%s: no floor in its collision' % zone)
    return floor, wall


LIGHT_SETS = ('default', 'dungeon', 'room')


def lights(romfs):
    """The light sets as lights.json holds them."""
    def one(name, file):
        b = open(os.path.join(romfs, 'bin', 'field', 'draw_env', name, file + '.gfblt'), 'rb').read()
        t = ca._tab(b, ca._u32(b, 0))

        def vec(k):
            return [round(ca.struct.unpack_from('<f', b, t[k] + 4 * i)[0], 6) if k in t else 0.0 for i in range(3)]
        strength = ca._f(b, t, 3) if 3 in t else 1.0
        return {'color': [round(c * strength, 6) for c in vec(5)], 'toward': vec(6)}

    out = {}
    for name in LIGHT_SETS:
        out[name] = {'ambient': [one(name, 'EnvAmbLight%d' % i)['color'] for i in range(4)],
                     'directed': [one(name, 'EnvDirLight%d' % i) for i in range(4)],
                     'shadow': one(name, 'EnvShadowLight')}
    return {'format': 1, 'sets': out}
