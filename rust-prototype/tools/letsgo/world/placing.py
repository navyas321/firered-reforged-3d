"""Where Let's Go's placement lists put a zone's cameras, effects, fog and sounds, as the zone file writes them. Pure. All the reading asks of
those four makers, so that a change to what they make leaves a kept reading standing (read_cache.py)."""
import math

from .zones import CELL

CAMERAS = 6
EFFECTS = 9                              # the placement list that holds them
NONE = 0xcbf29ce484222645             # a row's condition mark when it has none (FNV-1a of no name)
FOG = 28
SOUNDS = 21
NOT_PLAYED = frozenset((0x6c281bff,))


def grown(boxes, walked):
    """`boxes` [x0, z0, x1, z1], each side moved out by the one row or column of cells just past it where a walked cell of it is in no box
    (a cell is in a box when its middle is): FireRed's people stand up to a cell past where Let's Go's player could (BLAINE, at his stage)."""
    def inside(box, x, z):
        return box[0] <= x + 0.5 <= box[2] and box[1] <= z + 0.5 <= box[3]
    out = []
    for box in boxes:
        new = list(box)
        for side in range(4):
            axis, far = side % 2, side >= 2
            # the first cell past that side whose middle is not in the box
            line = math.floor(box[side] - 0.5) + 1 if far else math.ceil(box[side] - 0.5) - 1
            span = (box[1 - axis], box[3 - axis])
            past = [c for c in walked if c[axis] == line and span[0] <= c[1 - axis] + 0.5 <= span[1]]
            if any(not any(inside(b, *c) for b in boxes) for c in past):
                new[side] = float(line + 1 if far else line)
        out.append(new)
    return out


def cameras(rows, origin, walked=()):
    """The `cameras` of a zone from the rows of its list 6 (source.rows), in the file's order; `walked`: the zone's walked cells (`grown`)."""
    out = []
    for row in rows:
        if not row or 'camera' not in row:
            continue
        cam = row['camera']
        x, _, z = row['at']
        hx, _, hz = cam['half']
        if round(row.get('yaw', 0.0)) % 180 == 90:      # a box turned a quarter lies the other way round
            hx, hz = hz, hx
        box = [(x - hx) / CELL - origin[0], (z - hz) / CELL - origin[1], (x + hx) / CELL - origin[0], (z + hz) / CELL - origin[1]]
        out.append({'box': [round(v, 3) for v in box], 'eye': [round(v / CELL, 3) for v in cam['eye']],
                    'look': [round(v / CELL, 3) for v in cam['look']], 'fov': round(cam['fov'], 1),
                    **({'north': {k: [round(v / CELL, 3) for v in cam['north'][k]] for k in ('eye', 'look')}} if 'north' in cam else {})})
    for said, box in zip(out, grown([c['box'] for c in out], walked)):
        said['box'] = box
    return out


def effects(rows, origin):
    """The `effects` of a zone from the rows of its list 9 (source.rows): a row never put anywhere is left out (a script places it)."""
    out = []
    for row in rows:
        name = row and next((s for s in row['strings'] if s.endswith('.ptcl')), None)
        if not name:
            continue
        x, y, z = row['at']
        e = {'name': name.rsplit('/', 1)[-1][:-len('.ptcl')], 'file': name, 'at': [round(x / CELL - origin[0], 3), round(y / CELL, 3), round(z / CELL - origin[1], 3)],
             'turn': round(row['yaw'], 3), 'scale': [round(v, 4) for v in row['scale']]}
        if row.get('mark') not in (None, NONE):
            e['when'] = '%016x' % row['mark']
        out.append(e)
    return out


def fog(rows, origin):
    """The `fog` of a zone from the rows of its list 28 (source.rows), None where it places none. A floor holds one."""
    row = next((r for r in rows if r and r.get('fog')), None)
    if row is None:
        return None
    f, (x, y, z) = row['fog'], row['at']
    return {'colour': [round(c, 4) for c in f['colour']], 'near': round(f['near'] / CELL, 3), 'far': round(f['far'] / CELL, 3),
            'box': {'at': [round(x / CELL - origin[0], 3), round(y / CELL, 3), round(z / CELL - origin[1], 3)],
                    'half': [round(v / CELL, 3) for v in f['half']]}}


def sounds(rows, origin):
    """The `sounds` of a zone from the rows of its list 21 (source.rows)."""
    out = []
    for row in rows:
        if not row or 'sound' not in row or row['sound']['event'] in NOT_PLAYED:
            continue
        x, y, z = row['at']
        said = {'event': '%08x' % row['sound']['event'], 'at': [round(x / CELL - origin[0], 3), round(y / CELL, 3), round(z / CELL - origin[1], 3)]}
        if row['sound']['half']:
            said['half'] = [round(v / CELL, 3) for v in row['sound']['half']]
        out.append(said)
    return out
