"""Let's Go's own files, read into plain records: the zones' names, boxes, places in the files and warps. `romfs` is the folder the
player's Let's Go files lie in."""
import bisect
import glob
import math
import os
import re
import struct

import gfpak

from . import flat, gfbcol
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
    # the files carry the zone's name and "_00"; the Safari's carry the name alone, GO Park's lose the zone's number
    names = [zone + '_00', zone] + ([re.sub(r'\d+$', '', zone) + '_00'] if zone.startswith('gogo') else [])
    found = []
    for model in names:
        found = glob.glob(os.path.join(glob.escape(romfs), 'bin', 'field', 'model', '*', model + '_zone.gfbcol'))
        if found:
            break
    if len(found) != 1:
        raise WorldError('%s: %d zone boxes in the files' % (zone, len(found)))
    folder = os.path.basename(os.path.dirname(found[0]))
    pack = os.path.exists(os.path.join(romfs, 'bin', 'archive', 'field', folder, model + '.gfpak'))
    where = {('pack' if pack else 'room'): folder + '/' + model}
    if pack and not model.endswith('_00_00'):
        # a long zone is built of more than one pack: <zone>_2_00, _3_00 that are no zones of their own
        zones_named = set(zone_names(romfs).values())
        stem = os.path.join(glob.escape(romfs), 'bin', 'archive', 'field', folder, zone)
        more = sorted(os.path.basename(p)[:-len('.gfpak')] for p in glob.glob(stem + '_*_00.gfpak'))
        more = [folder + '/' + m for m in more if re.fullmatch(re.escape(zone) + r'_\d+_00', m) and m[:-3] not in zones_named]
        if more:
            where['more'] = more
    return folder, where


def area_packs(romfs, area):
    """The names of the packs in an area's folder that are no zone's own (nor a zone's further part, <zone>_2_00): where Let's Go keeps the
    area's sea and rivers, among others."""
    found = glob.glob(os.path.join(glob.escape(romfs), 'bin', 'archive', 'field', area, '*.gfpak'))
    zones = set(zone_names(romfs).values()) if found else set()
    names = (os.path.basename(p)[:-len('.gfpak')] for p in found)
    stems = lambda n: {n, re.sub(r'_00$', '', n), re.sub(r'_\d+_00$', '', n)}      # <zone>, <zone>_00 (the zone's own), <zone>_2_00
    return sorted(n for n in names if not stems(n) & zones)


def box(romfs, zone, folder, where):
    """(x0, z0, x1, z1) in units: the ground outline of the zone's box."""
    model = next(iter(where.values())).split('/')[1]
    path = os.path.join(romfs, 'bin', 'field', 'model', folder, model + '_zone.gfbcol')
    meshes = gfbcol.load(open(path, 'rb').read())
    if not meshes:
        raise WorldError('%s: its zone box does not read' % zone)
    xs = [float(v) for _, t in meshes for v in t[:, :, 0].ravel()]
    zs = [float(v) for _, t in meshes for v in t[:, :, 2].ravel()]
    return min(xs), min(zs), max(xs), max(zs)


def species(romfs):
    """{fnv1a64 of a Pokemon's name, as a placement row holds it: its number in the Pokedex}."""
    path = os.path.join(romfs, 'bin', 'pokelib', 'personal', 'monsname_hash_param.bin')
    if not os.path.isfile(path):
        return {}                                           # a made-up folder of a test places no Pokemon
    with open(path, 'rb') as f:
        b = f.read()
    out = {}
    for row in flat.vector(b, flat.table(b, flat.u32(b, 0))[0]):
        t = flat.table(b, row)
        if 0 in t and 1 in t:
            out[struct.unpack_from('<Q', b, t[0])[0]] = flat.u32(b, t[1]) & 0xffff
    return out


# The sort's hash a placement row and Let's Go's table of people both hold for a person.
PERSON_SORT = 776502767943543312


def person_models(romfs):
    """{a person's hash, as a placement row holds it (`who`): their model's folder name}: each record of chara_model_data.bin holds
    the model's path and, after it, the sort's hash and the person's."""
    path = os.path.join(romfs, 'bin', 'chara', 'table', 'chara_model_data.bin')
    if not os.path.isfile(path):
        return {}                                           # a made-up folder of a test seats nobody
    with open(path, 'rb') as f:
        b = f.read()
    paths = [(m.start(), m.group().decode()) for m in re.finditer(rb'bin/[\w/]+\.gfbmdl', b)]
    starts = [at for at, _ in paths]
    out = {}
    for m in re.finditer(re.escape(struct.pack('<Q', PERSON_SORT)), b):
        i = bisect.bisect(starts, m.start()) - 1
        if i >= 0:
            out[struct.unpack_from('<Q', b, m.start() + 8)[0]] = paths[i][1].rsplit('/', 3)[-3]
    return out


def records(romfs):
    """(zone name, its bytes, its record {list number: offset}) for every zone of the placement file."""
    names = zone_names(romfs)
    for _, b in gfpak.read(os.path.join(romfs, 'bin', 'archive', 'field', 'placement.gfpak')):
        try:
            zones = flat.vector(b, flat.table(b, flat.u32(b, 0))[0])
        except (KeyError, struct.error, IndexError):
            continue                                        # the pack holds other files too
        for z in zones:
            try:
                record = flat.table(b, z)
                name = names[flat.code(b, flat.table(b, flat.ref(b, record[0])), 1)]
            except (KeyError, struct.error, IndexError):
                continue
            yield name, b, record


def _child(b, t, k):
    return flat.table(b, flat.ref(b, t[k]))


def transform(b, t):
    """A row's place: dict(at=(x, y, z), yaw=degrees, scale=(x, y, z)); a field the file leaves out is 0."""
    return dict(at=(flat.number(b, t, 0), flat.number(b, t, 1), flat.number(b, t, 2)), yaw=flat.number(b, t, 4),
                scale=(flat.number(b, t, 6), flat.number(b, t, 7), flat.number(b, t, 8)))


def warps(romfs, lists=None):
    """{zone: [dict(at=(x, z), size=(x, z), yaw, to, arrive=(x, z), face)]}: each zone's warps (placement list 4) in the file's order,
    units of the zone's own area frame; `to` is None for a destination no table names."""
    names = zone_names(romfs)
    out = {}
    for name, b, record in (lists if lists is not None else records(romfs)):
        rows = out.setdefault(name, [])
        for row in (flat.vector(b, record[4]) if 4 in record else []):
            w = _child(b, flat.table(b, row), 0)
            here = transform(b, _child(b, w, 0))
            shape = _child(b, w, 7) if 7 in w else {}
            rows.append(dict(at=(here['at'][0], here['at'][2]), yaw=here['yaw'] + flat.number(b, shape, 4), size=(flat.number(b, shape, 6), flat.number(b, shape, 8)),
                             to=names.get(flat.code(b, w, 1)), arrive=(flat.number(b, w, 2), flat.number(b, w, 4)), face=flat.number(b, w, 5)))
            # A warp's row may name the model of its door's leaf, which stands where the row's transform says.
            leaf = next((s.replace('\\', '/').rsplit('/', 1)[-1] for s in _strings(b, row) if s.endswith('.gfbmdl')), None)
            if leaf:
                rows[-1]['leaf'] = dict(model=leaf, at=tuple(here['at']), turn=here['yaw'])
        for row in (flat.vector(b, record[25]) if 25 in record else []):      # a warp pad: a door one steps on
            w = _child(b, flat.table(b, row), 0)
            here = transform(b, _child(b, w, 0))
            shape = _child(b, w, 8) if 8 in w else {}
            rows.append(dict(at=(here['at'][0], here['at'][2]), yaw=here['yaw'], size=(flat.number(b, shape, 6), flat.number(b, shape, 8)),
                             to=names.get(flat.code(b, w, 2)), arrive=(flat.number(b, w, 3), flat.number(b, w, 5)), face=0.0))
    return out


def _strings(b, t, depth=0):
    """The strings a row holds, in the order met."""
    out = []
    if depth > 4 or not flat.is_table(b, t):
        return out
    for _, at in sorted(flat.table(b, t).items()):
        if at + 4 > len(b):
            continue
        v = flat.u32(b, at)
        q = at + v
        if not 0 < v < len(b) or q + 4 > len(b):
            continue
        if flat.is_table(b, q):
            out += _strings(b, q, depth + 1)
            continue
        n = flat.u32(b, q)
        s = b[q + 4:q + 4 + n]
        if 2 < n < 200 and len(s) == n and all(32 <= c < 127 for c in s):
            out.append(s.decode())
    return out


def _is_place(b, t):
    """A transform: a number (its x) in field 0, three scales in fields 6 to 8. A row's record can carry numbers in 6 to 8 too, but
    its field 0 is the table that holds the transform."""
    f = flat.table(b, t)
    if 0 in f and f[0] + 4 <= len(b) and 0 < flat.u32(b, f[0]) < len(b) and flat.is_table(b, flat.ref(b, f[0])):
        return False
    return all(k in f and 0.001 < abs(flat.number(b, f, k)) < 1000 for k in (6, 7, 8))


def _placed(b, row):
    """(the table that holds the row's transform in its field 0, the transform), going down the row's first fields; None."""
    t = row
    for _ in range(4):
        f = flat.table(b, t)
        if 0 not in f:
            return None
        u = flat.ref(b, f[0])
        if not flat.is_table(b, u):
            return None
        if _is_place(b, u):
            return f, flat.table(b, u)
        t = u
    return None


def rows(b, record, number):
    """The rows of one list of a zone's record, in the file's order: None for a row with no place, else dict(at=(x, y, z), yaw, scale,
    strings, size=(x, z) or None, turn (the shape's own)). The list number says where a row keeps its shape."""
    out = []
    for row in (flat.vector(b, record[number]) if number in record else []):
        found = _placed(b, row) if flat.is_table(b, row) else None
        if found is None:
            out.append(None)
            continue
        holder, place = found
        here = transform(b, place)
        if here['at'] == (0.0, 0.0, 0.0):                   # never put anywhere: a script places it
            out.append(None)
            continue
        here['strings'] = _strings(b, row)
        # A row's version mark (field 10 of its transform): a condition's hash, of which spots.EEVEE_ONLY is the other game's.
        here['mark'] = struct.unpack_from('<Q', b, place[10])[0] if 10 in place else None
        here['size'], here['turn'] = None, 0.0
        if number == 1:                                     # who stands: the sort's and the one's hashes (a person, or one of Let's Go's Pokemon)
            here['who'] = tuple(struct.unpack_from('<Q', b, holder[k])[0] if k in holder else None for k in (1, 2))
        if number == 6 and 4 in holder and 2 in holder:     # a camera of a part of a map: its box, the eye and the point looked at from there
            box, eye = _child(b, holder, 2), _child(b, holder, 4)
            here['camera'] = {'half': tuple(flat.number(b, box, k) for k in (6, 7, 8)), 'eye': tuple(flat.number(b, eye, k) for k in (0, 1, 2)),
                              'look': (flat.number(b, holder, 8), flat.number(b, holder, 9)), 'fov': math.degrees(flat.number(b, holder, 5))}
            # Kind 2 (field 10) slides along north to south: the eye above at the box's south end, a second eye and look at its north.
            if 10 in holder and flat.u32(b, holder[10]) == 2 and 11 in holder:
                second = _child(b, holder, 11)
                if 1 in second or 2 in second:
                    here['camera']['north'] = {'eye': tuple(flat.number(b, second, k) for k in (0, 1, 2)),
                                               'look': (flat.number(b, holder, 15), flat.number(b, holder, 16))}
        if number == 28:                                    # a fog volume: its box, the distances it grows over and its colour
            box = _child(b, holder, 2)
            here['fog'] = {'half': tuple(flat.number(b, box, k) for k in (6, 7, 8)), 'near': flat.number(b, holder, 5),
                           'far': flat.number(b, holder, 6), 'colour': tuple(flat.number(b, holder, k) for k in (8, 9, 10))}
        if number == 21 and 4 in holder:                    # a sound point: the event that starts it and, of a box (sort 2), half its sides
            box = _child(b, holder, 2) if 1 in holder and flat.u32(b, holder[1]) == 2 else None
            here['sound'] = {'event': flat.u32(b, holder[4]), 'half': box and tuple(flat.number(b, box, k) for k in (6, 7, 8))}
        if number == 26:                                    # a moving floor: which way it carries (0 none) and its sort
            here['way'] = flat.u32(b, holder[7]) if 7 in holder else 0
            here['type'] = flat.u32(b, holder[6]) if 6 in holder else 0
            if 2 in holder:                                  # the box it moves over, half each way
                box = _child(b, holder, 2)
                here['half'] = (flat.number(b, box, 6), flat.number(b, box, 8))
        if number in (14, 17) and 2 in holder:
            shape = _child(b, holder, 2)
            x, z = (4, 6) if number == 17 else (6, 8)         # list 17 keeps width and depth in the row's own fields
            where = holder if number == 17 else shape
            here['size'] = (flat.number(b, where, x), flat.number(b, where, z))
            here['turn'] = flat.number(b, shape, 4)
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
        for pack in [where['pack']] + where.get('more', []):
            for _, b in gfpak.read(os.path.join(romfs, 'bin', 'archive', 'field', *(pack + '.gfpak').split('/'))):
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
        t = flat.table(b, flat.u32(b, 0))

        def vec(k):
            return [round(struct.unpack_from('<f', b, t[k] + 4 * i)[0], 6) if k in t else 0.0 for i in range(3)]
        strength = flat.number(b, t, 3) if 3 in t else 1.0
        return {'color': [round(c * strength, 6) for c in vec(5)], 'toward': vec(6)}

    out = {}
    for name in LIGHT_SETS:
        out[name] = {'ambient': [one(name, 'EnvAmbLight%d' % i)['color'] for i in range(4)],
                     'directed': [one(name, 'EnvDirLight%d' % i) for i in range(4)],
                     'shadow': one(name, 'EnvShadowLight')}
    return {'format': 1, 'sets': out}
