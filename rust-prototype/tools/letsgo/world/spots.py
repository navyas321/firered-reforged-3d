"""A zone's spots (FORM.md) from the rows of Let's Go's placement lists. Pure: rows are what source.rows() gives, in the area's frame."""
import math
import re

from .zones import CELL, WorldError, facing

# placement list number -> (kind of spot, what the kind's own keys are)
KINDS = {1: 'person', 15: 'trainer', 13: 'item', 17: 'a', 14: 'step', 24: 'heal', 2: 'object', 26: 'mover', 5: 'plant'}
FACED = ('person', 'trainer', 'heal')
MODELLED = ('object', 'plant')
# Let's Go puts both versions' things in one spot, each row marked (D-1542: the maker takes the Pikachu game's): the Eevee game's mark.
EEVEE_ONLY = 0xf28734215c62915f
# Let's Go places a Chansey beside the nurse in each Center; FireRed has no such person. The FNV-1a hashes of "poke" (the row's sort)
# and of Chansey's name as a placement row holds it.
CHANSEY = (0xfb0600093042adfc, 0x1bda85d17717940)
NONE = 0xcbf29ce484222645             # a row's condition mark when it has none
# Let's Go's Pokemon that FireRed places itself as its story goes (Snorlax, the three birds, Mewtwo): never stood by Let's Go's rows.
STORY = (143, 144, 145, 146, 150)


def name_of(path):
    return path.replace('\\', '/').rsplit('/', 1)[-1]


def model_of(strings):
    return next((name_of(s) for s in strings if s.endswith('.gfbmdl')), None)


def patch_of(strings):
    """The name of the collision file of a row that is a patch of tall grass, or None."""
    return next((name_of(s) for s in strings if re.search(r'_enc_?\d*\.gfbcol$', s) and name_of(s) != 'sky_enc.gfbcol'), None)     # that one is met flying


def covered(at, size, turn):
    """The cells whose middle a box of `size` [x, z] cells about `at`, turned `turn` degrees, holds; the cell under `at` when none."""
    w, d = size if int(round(turn / 90.0)) % 2 == 0 else (size[1], size[0])
    xs = [i for i in range(math.floor(at[0] - w / 2), math.ceil(at[0] + w / 2)) if at[0] - w / 2 - 0.01 <= i + 0.5 <= at[0] + w / 2 + 0.01]
    zs = [i for i in range(math.floor(at[1] - d / 2), math.ceil(at[1] + d / 2)) if at[1] - d / 2 - 0.01 <= i + 0.5 <= at[1] + d / 2 + 0.01]
    xs, zs = xs or [math.floor(at[0])], zs or [math.floor(at[1])]
    return [[x, z] for z in zs for x in xs]


def shut_under(cells, rows):
    """The zone's cell rows with the cell under each helper shut: she stands there and says nothing."""
    out = [list(row) for row in cells]
    for s in rows:
        if s['kind'] == 'helper':
            x, z = s['cell']
            out[z][x] = '#'
    return [''.join(row) for row in out]


def spots(zone, lists, origin, width, height, grass_of=None, dex=None, models=None):
    """`lists` {list number: rows}. The number <n> of an id counts the rows of the kind in the file's order, those left out included, so
    an id stays the same however much of a zone is read. A row with no place, or outside the zone's grid, is left out. A patch of tall grass is
    one row with one clump's model: with `grass_of(row)`, its spot names the cells the patch covers, and the clump stands on each.
    A person's row that places one of Let's Go's Pokemon (`dex`: {its name's hash: its number}) says which (`pokemon`, `turn`): stood.py."""
    out, count = [], {}
    for number in sorted(KINDS):
        kind = KINDS[number]
        for row in lists.get(number, []):
            n = count.get(kind, 0)
            count[kind] = n + 1
            if row is None or row.get('mark') == EEVEE_ONLY:
                continue
            if kind == 'plant' and any(name_of(t) == 'sky_enc.gfbcol' for t in row['strings']):      # met flying: Let's Go shows nothing there
                continue
            x, y, z = (row['at'][0] / CELL - origin[0], row['at'][1] / CELL, row['at'][2] / CELL - origin[1])
            cell = [math.floor(x), math.floor(z)]
            if not (0 <= cell[0] < width and 0 <= cell[1] < height):
                continue
            s = {'id': '%s:%s:%d' % (zone, kind, n), 'kind': kind, 'cell': cell, 'at': [round(x, 3), round(y, 3), round(z, 3)]}
            if number == 1 and row.get('who') == CHANSEY and lists.get(24):      # in a Center she is a helper, no person FireRed's could be laid on
                out.append(dict(s, id='%s:helper:%d' % (zone, n), kind='helper', model='pm0113_00', turn=round(row['yaw'], 3), scale=[1, 1, 1],
                                at=[cell[0] + 0.5, s['at'][1], s['at'][2]]))      # across, on her cell's middle as the game stands the nurse
                continue
            if kind in FACED:
                s['facing'] = facing(row['yaw'])
            if kind == 'person':
                who = row.get('who')
                kept = (dex or {}).get(who[1]) if who and who[0] == CHANSEY[0] and row.get('mark') in (None, NONE) else None
                if kept and kept not in STORY:
                    s.update(pokemon='pm%04d_00' % kept, turn=round(row['yaw'], 3))
                pose = next((t for t in row['strings'] if '.' not in t and '/' not in t), None)
                if pose:
                    s['pose'] = pose
                    if pose.startswith('chairwait') and who and models and who[1] in models:      # who sits in a gym's stands
                        s['sits'] = models[who[1]]      # not `model`: make_zone builds a piece of every spot that has one
            if kind == 'step':
                size = row['size'] or (CELL, CELL)
                s['cells'] = [c for c in covered((x, z), (size[0] / CELL, size[1] / CELL), row['yaw'] + row['turn'])
                              if 0 <= c[0] < width and 0 <= c[1] < height]
            if kind == 'mover':
                s.update(way=row['way'], type=row['type'])
                if row.get('half'):
                    s['half'] = [round(v / CELL, 3) for v in row['half']]
            if kind in MODELLED:
                model = model_of(row['strings'])
                if model is None:
                    continue
                s.update(model=model, turn=round(row['yaw'], 3), scale=[round(v, 4) for v in row['scale']])
                if row.get('mark') not in (None, NONE):      # Let's Go stands it only while a condition of its own holds
                    s['conditioned'] = True
                if grass_of and patch_of(row['strings']):
                    s['cells'] = grass_of(row)
            out.append(s)
    return out


def patches(lists, origin, collision_of):
    """The triangles of the zone's tall grass, placed in the area's frame. `lists` {5: rows}; `collision_of(name)` gives the meshes of a
    patch's collision file."""
    out = []
    for row in lists.get(5, []):
        name = row and patch_of(row['strings'])
        if not name:
            continue
        meshes = collision_of(name)
        if not meshes:
            raise WorldError('the tall grass %s is not in the files' % name)
        a = math.radians(row['yaw'])
        for _, triangles in meshes:
            p = triangles * row['scale']
            x, z = p[:, :, 0], p[:, :, 2]
            placed = p.copy()
            placed[:, :, 0] = x * math.cos(a) + z * math.sin(a) + row['at'][0]
            placed[:, :, 1] = p[:, :, 1] + row['at'][1]
            placed[:, :, 2] = z * math.cos(a) - x * math.sin(a) + row['at'][2]
            out += list(placed)
    return out
