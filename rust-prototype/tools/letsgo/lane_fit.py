"""R17 (LOOK-route17-sparse): a corridor's model fitted to FireRed's corridor.

A `lane` map (MAPS[...]['lane']) is a road of one width whose Let's Go model is of another width and about a score of rows longer:
the model's two fence lines are put on FireRed's two rails, its ground is stretched between them, and its length lies on the map's
own rows. Pure functions: the numbers are read from the model and from FireRed's cells, none is written in a table.
"""
import world_fit

QUARTER = 0.25
MIN_RUN = 5          # a row whose longest walkable run is shorter is a cross row: it takes the next row's rails
NEAR_LINE = 1.0      # a thing this near a model line keeps its distance to that line
STRETCH = ('ground', 'rock', 'water')    # parts that move vertex by vertex; every other part moves whole


def model_lines(fences, ground):
    """The two x (a < b, quarter cells) where most of the model's fence parts stand. Each holds a quarter of all the fence parts
    and spans 80% of the ground's length, else a ValueError says the flag is wrong."""
    if not fences or not ground:
        raise ValueError('a lane map needs fence parts and ground parts in its model')
    count = {}
    for p in fences:
        k = round(p['centre'][0] / QUARTER) * QUARTER
        count[k] = count.get(k, 0) + 1
    # A fence line is the busiest quarter-cell bin and its two neighbours' sum (a line's pieces are not all on one bin).
    near = lambda k: sum(count.get(k + d * QUARTER, 0) for d in (-1, 0, 1))
    first = max(count, key=near)
    rest = {k: v for k, v in count.items() if abs(k - first) >= 2.0}
    if not rest:
        raise ValueError('a lane map needs two fence lines in its model, it has one')
    second = max(rest, key=near)
    z0, z1 = min(p['bbox'][2] for p in ground), max(p['bbox'][3] for p in ground)
    out = []
    for k in sorted((first, second)):
        mine = [p for p in fences if abs(p['centre'][0] - k) <= QUARTER * 1.5]
        if len(mine) * 4 < len(fences):
            raise ValueError(f'a lane map needs two fence lines each of a quarter of the fence parts: the line at {k} has {len(mine)} of {len(fences)}')
        span = max(p['bbox'][3] for p in mine) - min(p['bbox'][2] for p in mine)
        if span < 0.8 * (z1 - z0):
            raise ValueError(f'the fence line at {k} spans {span:.1f} rows of the ground\'s {z1 - z0:.1f}')
        out.append(k)
    return out[0], out[1]


def rail_table(fm, walkable):
    """[(A, B)] per row: the cell just west of the longest run of walkable cells and the cell just east of it. A row with two
    equal longest runs or one under MIN_RUN takes the next row's values (the last row, the one before)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    rows = []
    for z in range(h):
        runs, start = [], None
        for x in range(w + 1):
            ok = x < w and walkable(fm, x, z)
            if ok and start is None:
                start = x
            elif not ok and start is not None:
                runs.append((x - start, start, x - 1))
                start = None
        runs.sort(reverse=True)
        if not runs or runs[0][0] < MIN_RUN or (len(runs) > 1 and runs[1][0] == runs[0][0]):
            rows.append(None)
        else:
            rows.append((runs[0][1] - 1, runs[0][2] + 1))
    for z in range(h):
        if rows[z] is None:
            k = z + 1
            while k < h and rows[k] is None:
                k += 1
            if k >= h:
                k = z - 1
                while k >= 0 and rows[k] is None:
                    k -= 1
            rows[z] = rows[k] if 0 <= k < h else (0, w - 1)
    return rows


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
                if abs(cx - a) <= NEAR_LINE:      # a thing near a model line keeps its distance to that line
                    cx2 = cx + (rA - a)
                elif abs(cx - b) <= NEAR_LINE:
                    cx2 = cx + (rB - b)
                for v in comp:
                    x, z = tile(v)
                    out[v] = ((x + cx2 - cx - tx) / s, out[v][1], (z + cz2 - cz - tz) / s)
        positions[mi] = out
    return positions, dict(a=a, b=b, dz=dz, table=table)
