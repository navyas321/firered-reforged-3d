"""R17 (LOOK-route17-sparse): a corridor's model fitted to FireRed's corridor.

A `lane` map (MAPS[...]["lane"]) is a road whose Let's Go model is of another width: the model's two fence lines are put on FireRed's two rails,
its ground is stretched between them, and its road is laid end to end on the map's rows (its north end at the map's north edge, its south end
at the south edge: where FireRed's road meets the maps that hold its gate houses). Pure functions: the numbers are read from the model and from
FireRed's cells, none is written in a table.
"""
import math

import world_fit

STRETCH = ('ground', 'rock', 'water')    # parts that move vertex by vertex; every other part moves whole

# The behaviours FireRed lets one only surf on (pokefirered src/metatile_behavior.c sBehaviorSurfable: MB_POND_WATER, MB_FAST_WATER,
# MB_DEEP_WATER, MB_WATERFALL, MB_OCEAN_WATER, MB_UNUSED_WATER, MB_CYCLING_ROAD_WATER, the four currents). Such a cell is water even where
# its collision bits are clear: Route 17's MB_CYCLING_ROAD_WATER cells (collision 0, elevation 1) are never ridden on the bike.
SURFABLE = frozenset((0x10, 0x11, 0x12, 0x13, 0x15, 0x1A, 0x1B, 0x50, 0x51, 0x52, 0x53))


def rides(fm, x, z):
    """A cell FireRed lets the player onto on foot or on the bike, by its collision and its behaviour: inside the map, not blocked ('X'),
    not water ('W'), and not a behaviour one only surfs on (SURFABLE). A ledge ('L') is ridden over (jumped)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    return 0 <= x < w and 0 <= z < h and fm['tiles'][z][x] not in 'XW' and fm['behaviors'][z * w + x] not in SURFABLE


def model_lines(fences, ground):
    """The two x (a < b) the model's fence lines stand on: the two centres (the middle of a part's own x extent) that the most fence parts
    share, exactly (Route 17's: 696 parts each at 7.5 and 21.0, the next 156). A ValueError says the flag is wrong when the model has no
    fence parts or no ground, and says the lines cannot be told when the second and third centres are shared by as many parts."""
    if not fences or not ground:
        raise ValueError('a lane map needs fence parts and ground parts in its model')
    count = {}
    for p in fences:
        c = (p['bbox'][0] + p['bbox'][1]) / 2
        count[c] = count.get(c, 0) + 1
    top = sorted(count, key=lambda c: -count[c])
    if len(top) < 2:
        raise ValueError('a lane map needs two fence lines in its model, it has one')
    if len(top) > 2 and count[top[2]] == count[top[1]]:
        raise ValueError('the fence lines cannot be told: x %r is the centre of %d parts, and x %r and %r of %d each'
                         % (top[0], count[top[0]], top[1], top[2], count[top[1]]))
    return tuple(sorted(top[:2]))


def _runs(fm, walkable, z):
    """[(length, first x, last x)] of the runs of walkable cells in row z."""
    w = len(fm['tiles'][0])
    runs, start = [], None
    for x in range(w + 1):
        ok = x < w and walkable(fm, x, z)
        if ok and start is None:
            start = x
        elif not ok and start is not None:
            runs.append((x - start, start, x - 1))
            start = None
    return runs


def ends(fm, maps):
    """(before, after): the rows of the maps beyond the lane map's north and south edges (its `up` and `down` connections), in the lane
    map's own columns: a connected map's column 0 stands at this map's column `offset` (pokefirered src/fieldmap.c:202 and :242). `before`
    is the north map's rows in order (its last one borders row 0), `after` the south map's (its first borders the last row); none when the
    map has no such connection. A lane column the connected map does not have stops the fit."""
    w = len(fm['tiles'][0])
    out = {'up': [], 'down': []}
    for c in fm['connections']:
        if c['direction'] not in out:
            continue
        nb = maps[c['map']]['tiles']
        cols = [x - c['offset'] for x in range(w)]
        if cols[0] < 0 or cols[-1] >= len(nb[0]):
            raise ValueError('%s: the lane\'s columns 0..%d are %d..%d of %s, which has %d' % (fm['id'], w - 1, cols[0], cols[-1], c['map'], len(nb[0])))
        out[c['direction']] = [''.join(row[x] for x in cols) for row in nb]
    return out['up'], out['down']


def rail_table(fm, walkable, before=(), after=()):
    """{row: (A, B)}: FireRed's two rails, the blocked cells just west and just east of the lane in that row, for the map's rows and the
    `before` rows above row 0 (rows -1, -2, ...) and `after` rows past the last (`ends`: FireRed's road goes on straight into the maps
    beyond, Route 16's last rows and Route 18's first hold Route 17's rails). The lane is the corridor of walkable runs that join row to
    row: it starts at the first of the map's own rows whose run is the longest of the map, and goes up and down from there; in each row the
    lane is every run that touches the lane of the row before, from the first of them to the last (a cell blocked between them, a sign or a
    post on the road, stands in the lane). Two longest runs in the starting row, a row with no run touching the lane before it, or a lane
    that reaches the side (no rail there) stop the fit with a ValueError that names the row."""
    nb, h = len(before), len(fm['tiles'])
    grid = dict(tiles=list(before) + list(fm['tiles']) + list(after))
    w, n = len(grid['tiles'][0]), len(grid['tiles'])
    runs = [_runs(grid, walkable, z) for z in range(n)]
    own = range(nb, nb + h)
    if not any(runs[z] for z in own):
        raise ValueError('a lane map needs a row with walkable cells')
    longest = max(r[0] for z in own for r in runs[z])
    anchor = next(z for z in own if any(r[0] == longest for r in runs[z]))
    starts = [r for r in runs[anchor] if r[0] == longest]
    if len(starts) > 1:
        raise ValueError('row %d: the lane cannot start: runs %s are both the longest (%d)' % (anchor - nb, [(r[1], r[2]) for r in starts], longest))
    rows = {anchor: (starts[0][1], starts[0][2])}
    for order in (range(anchor + 1, n), range(anchor - 1, -1, -1)):
        prev = rows[anchor]
        for z in order:
            touch = [r for r in runs[z] if r[1] <= prev[1] and r[2] >= prev[0]]
            if not touch:
                raise ValueError('row %d: no walkable run touches the lane of the row before (%d..%d)' % (z - nb, prev[0], prev[1]))
            prev = (min(r[1] for r in touch), max(r[2] for r in touch))
            rows[z] = prev
    out = {}
    for z in range(n):
        A, B = rows[z][0] - 1, rows[z][1] + 1
        if A < 0 or B >= w:
            raise ValueError('row %d: the lane %d..%d reaches the side of the map, where FireRed has no rail' % (z - nb, A + 1, B - 1))
        out[z - nb] = (A, B)
    return out


def rail_cells(fm, walkable, keep_out=lambda x, z: False):
    """The blocked cells that touch (8 neighbours) a walkable cell and are not `keep_out` (a tree metatile, a sign cell)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    out = set()
    for z in range(h):
        for x in range(w):
            if walkable(fm, x, z) or keep_out(x, z):
                continue
            if any(walkable(fm, x + dx, z + dz) for dx in (-1, 0, 1) for dz in (-1, 0, 1) if (dx or dz)):
                out.add((x, z))
    return out


def length_fit(ground):
    """(g0, g1): the model's road, its ground's north and south ends. It is laid end to end on the map's rows: g0 at the map's north edge
    (-0.5, the top of row 0), g1 at the south edge (h - 0.5), and a z between them in proportion (`laid`)."""
    return min(p['bbox'][2] for p in ground), max(p['bbox'][3] for p in ground)


def laid(z, length, h):
    """A z of the model on the map's rows (`length_fit`): -0.5 + h (z - g0) / (g1 - g0), so g0 and g1 land on the edges exactly."""
    g0, g1 = length
    return -0.5 + h * ((z - g0) / (g1 - g0))     # (g1 - g0) / (g1 - g0) is 1 exactly: g1 lands on h - 0.5


def row_of(z):
    """The row a fitted z stands in: row r spans r - 0.5 up to r + 0.5 (the rows past the map's ends are the maps beyond's, `ends`)."""
    return math.floor(z + 0.5)


def move(x, z, a, b, table, length, h):
    """Where a point (tile coordinates, the model's own place) goes: its z laid on the map's rows (`length_fit`), and across the lane
    between the two rails of that row (`rail_table`, which holds every row a point of the model reaches). Outside the model's lines the
    point keeps its distance to the line."""
    z2 = laid(z, length, h)
    A, B = table[row_of(z2)]
    if x < a:
        x2 = x + (A - a)
    elif x > b:
        x2 = x + (B - b)
    else:
        x2 = A + (x - a) * (B - A) / (b - a)
    return x2, z2


def fit(m, root, decode, fm, aparts, walkable, log=print):
    """The fit of one model to one lane map: returns (positions, info). `positions` is {mesh index: [(x, y, z)] in the model's own
    units} for gf2glb.decode_vertices (`_pos`); `info` holds the numbers the importer checks and logs."""
    tx, tz, s = root
    kinds = {p['key']: p for p in aparts}
    fences = [p for p in aparts if p['kind'] == 'fence']
    ground = [p for p in aparts if p['kind'] == 'ground']
    a, b = model_lines(fences, ground)
    h = len(fm['tiles'])
    length = length_fit(ground)
    # the rows the model reaches, past the map's ends too: the rails there are the maps beyond's (`ends`)
    first = row_of(laid(min(p['bbox'][2] for p in aparts), length, h))
    last = row_of(laid(max(p['bbox'][3] for p in aparts), length, h))
    before, after = fm['ends']
    need_before, need_after = max(0, -first), max(0, last - (h - 1))
    if need_before > len(before) or need_after > len(after):
        raise ValueError('%s: the model reaches rows %d..%d, the maps beyond hold %d row(s) above and %d below'
                         % (fm['id'], first, last, len(before), len(after)))
    table = rail_table(fm, walkable, before[len(before) - need_before:], after[:need_after])
    positions = {}
    for gi, grp in enumerate(m['groups']):
        mi = grp['mesh']
        mesh = m['meshes'][mi]
        n, cols = decode(mesh)
        out = positions.get(mi) or [tuple(p) for p in cols[0]]
        for comp in world_fit._components(n, [p['faces'] for p in mesh['polys']]):
            part = kinds.get((gi, min(comp)))
            tile = lambda v: (out[v][0] * s + tx, out[v][2] * s + tz)
            if part is not None and part['kind'] in STRETCH:
                for v in comp:
                    x, z = tile(v)
                    x2, z2 = move(x, z, a, b, table, length, h)
                    out[v] = ((x2 - tx) / s, out[v][1], (z2 - tz) / s)
            else:
                cx = sum(tile(v)[0] for v in comp) / len(comp)
                cz = sum(tile(v)[1] for v in comp) / len(comp)
                cz2 = laid(cz, length, h)
                rA, rB = table[row_of(cz2)]
                # a whole thing keeps its distance to the model line nearest it (it is not stretched with the ground between the lines)
                cx2 = cx + (rA - a) if abs(cx - a) <= abs(cx - b) else cx + (rB - b)
                for v in comp:
                    x, z = tile(v)
                    out[v] = ((x + cx2 - cx - tx) / s, out[v][1], (z + cz2 - cz - tz) / s)
        positions[mi] = out
    return positions, dict(a=a, b=b, ends=length, beyond=(need_before, need_after), table=table)
