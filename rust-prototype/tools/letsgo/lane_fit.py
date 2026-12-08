"""R17 (LOOK-route17-sparse): a corridor's model fitted to FireRed's corridor.

A `lane` map (MAPS[...]["lane"]) is a road whose Let's Go model is of another width and about a score of rows longer:
the model's two fence lines are put on FireRed's two rails, its ground is stretched between them, and its length lies on the map's
own rows. Pure functions: the numbers are read from the model and from FireRed's cells, none is written in a table.
"""
import world_fit

QUARTER = 0.25       # the bin the model's fence parts are counted in (the cell's own quarter, as the importer's sub-cells)
STRETCH = ('ground', 'rock', 'water')    # parts that move vertex by vertex; every other part moves whole


def model_lines(fences, ground):
    """The two x (a < b, quarter cells) where the model's fence parts stand: the busiest quarter-cell bin with its two neighbours (a line's
    pieces are not all on one bin), then the busiest of the fence parts that are not that line's. A ValueError says the flag is wrong when the
    model has no fence parts, no ground, or one line only."""
    if not fences or not ground:
        raise ValueError('a lane map needs fence parts and ground parts in its model')
    key = lambda p: round(p['centre'][0] / QUARTER) * QUARTER

    def busiest(parts):
        count = {}
        for p in parts:
            count[key(p)] = count.get(key(p), 0) + 1
        near = lambda k: sum(count.get(k + d * QUARTER, 0) for d in (-1, 0, 1))
        return max(count, key=near)

    first = busiest(fences)
    rest = [p for p in fences if abs(key(p) - first) > QUARTER]       # (the first line's own parts are the bin and its two neighbours)
    if not rest:
        raise ValueError('a lane map needs two fence lines in its model, it has one')
    second = busiest(rest)
    return tuple(sorted((first, second)))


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


def _longest(runs):
    """The longest of `runs`, None when there is none or two are equally long."""
    runs = sorted(runs, reverse=True)
    return None if not runs or (len(runs) > 1 and runs[1][0] == runs[0][0]) else runs[0]


def rail_table(fm, walkable):
    """[(A, B)] per row: the cell just west of the lane's run in that row and the cell just east of it. The lane is the corridor of walkable
    runs that join row to row: it starts at the row with the longest run of the map and goes up and down from there, in each row taking the
    longest run that touches the run of the row before. A row with no such run, or two equally long, takes the next row's values (the
    last row, the one before)."""
    h = len(fm['tiles'])
    runs = [_runs(fm, walkable, z) for z in range(h)]
    if not any(runs):
        raise ValueError('a lane map needs a walkable run')
    anchor = max(range(h), key=lambda z: (max((r[0] for r in runs[z]), default=0), -z))
    rows = [None] * h
    rows[anchor] = _longest(runs[anchor])
    for order in (range(anchor + 1, h), range(anchor - 1, -1, -1)):
        prev = rows[anchor]
        for z in order:
            rows[z] = _longest([r for r in runs[z] if prev and r[1] <= prev[2] and r[2] >= prev[1]])
            prev = rows[z] or prev
    rails = [(r[1] - 1, r[2] + 1) if r else None for r in rows]
    for z in range(h):
        if rails[z] is None:
            k = z + 1
            while k < h and rails[k] is None:
                k += 1
            if k >= h:
                k = z - 1
                while k >= 0 and rails[k] is None:
                    k -= 1
            if not 0 <= k < h:
                raise ValueError('a lane map needs a row with a lane in it')
            rails[z] = rails[k]
    return rails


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


def row_shift(ground, h):
    """The model's ground z-extent centred on the map's rows."""
    z0, z1 = min(p['bbox'][2] for p in ground), max(p['bbox'][3] for p in ground)
    return (h - 1) / 2 - (z0 + z1) / 2


def move(x, z, a, b, table, dz):
    """Where a point (tile coordinates, the model's own place) goes: its row on the map's own rows, and across the lane between
    the two rails of that row. Outside the model's lines the point keeps its distance to the line."""
    z2 = z + dz
    r = min(max(int(round(z2)), 0), len(table) - 1)
    A, B = table[r]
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
    table = rail_table(fm, walkable)
    dz = row_shift(ground, len(fm['tiles']))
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
                    x2, z2 = move(x, z, a, b, table, dz)
                    out[v] = ((x2 - tx) / s, out[v][1], (z2 - tz) / s)
            else:
                cx = sum(tile(v)[0] for v in comp) / len(comp)
                cz = sum(tile(v)[1] for v in comp) / len(comp)
                cx2, cz2 = move(cx, cz, a, b, table, dz)
                rA, rB = table[min(max(int(round(cz + dz)), 0), len(table) - 1)]
                # a whole thing keeps its distance to the model line nearest it (it is not stretched with the ground between the lines)
                cx2 = cx + (rA - a) if abs(cx - a) <= abs(cx - b) else cx + (rB - b)
                for v in comp:
                    x, z = tile(v)
                    out[v] = ((x + cx2 - cx - tx) / s, out[v][1], (z + cz2 - cz - tz) / s)
        positions[mi] = out
    return positions, dict(a=a, b=b, dz=dz, table=table)
