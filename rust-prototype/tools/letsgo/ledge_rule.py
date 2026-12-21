"""The ledge rule (R24), alone and with no import of its own, so the field importer and tools/world_gaps_report.py (which runs where the
importer's own imports are not installed) call the one rule: a ledge cell, the way it is jumped, whether the model's ground has its own ledge
there, and the grid's bilinear sample the rule reads the ground by (terrain.sample is this one)."""


def sample(res, grid, x, z):
    """Bilinear height of a grid at tile coordinates, clamped at the edges (as models.rs Heights::at)."""
    H, W = len(grid), len(grid[0])
    gx = min(max((x + 0.5) * res - 0.5, 0), W - 1)
    gz = min(max((z + 0.5) * res - 0.5, 0), H - 1)
    x0, z0 = int(gx), int(gz)
    x1, z1 = min(x0 + 1, W - 1), min(z0 + 1, H - 1)
    fx, fz = gx - x0, gz - z0
    top = grid[z0][x0] * (1 - fx) + grid[z0][x1] * fx
    bottom = grid[z1][x0] * (1 - fx) + grid[z1][x1] * fx
    return top * (1 - fz) + bottom * fz


# A ledge is a cell whose behaviour is a jump (pokefirered include/constants/metatile_behaviors.h:47-50, MB_JUMP_EAST 0x38 to MB_JUMP_SOUTH 0x3B;
# src/event_object_movement.c:8303 GetLedgeJumpDirection: the player jumps a cell only by its behaviour), jumped the way the behaviour says.
LEDGE_DROPS = {0x38: (1, 0), 0x39: (-1, 0), 0x3a: (0, -1), 0x3b: (0, 1)}  # world_fill.rs ledge_drop: the way each is jumped


TOWN_NO_STEP = 0.05      # tiles: a fall across a town ledge's jump under this is no step of the model's own (Fuchsia's 0.002 to 0.004: flat ground)


def ledge_stepped(res, grid, x, z, d, least=0.0):
    """R24: a ledge is a cell with a jump behaviour (MB_JUMP_*, `LEDGE_DROPS`: the way it is jumped is the behaviour's). The model steps at it when
    the ground falls across its whole jump: the ground at the ledge cell's middle is higher than at the middle of the cell it is jumped onto. No
    number: a ground that does not fall there has no ledge and gets FireRed's drop. The two heights are the grid's own samples at the two cells'
    middles (a middle lies halfway between four samples, `res` being even: each is weighed by a half of a half, so equal samples give their own
    value exactly), compared as they are. `least`: the fall under which it is no step (a town's TOWN_NO_STEP; 0 elsewhere)."""
    return sample(res, grid, x, z) > sample(res, grid, x + d[0], z + d[1]) + least


def ledge_edge_falls(res, grid, x, z, d, least=0.0):
    """BUG-247379e8: the ground falls across the jump EDGE of ledge cell (x, z): from the quarter before the edge to the quarter after it, the two
    ground quads either side of it where the game draws the cliff face (world_fill.rs ledge_face_quad, a quad's middle a quarter from the edge).
    No number, as `ledge_stepped`: a model whose own step lies half a cell early passes the middle-to-middle test and leaves the face on level
    ground (a flat slab); it falls nowhere across the edge, so the ledge gets FireRed's drop. `least`: the fall under which it is flat ground (a town's TOWN_NO_STEP; 0 elsewhere)."""
    return sample(res, grid, x + d[0] * 0.25, z + d[1] * 0.25) > sample(res, grid, x + d[0] * 0.75, z + d[1] * 0.75) + least


def ledge_step_off_the_face(res, grid, x, z, d, step):
    """Ledge slabs part 2 (a): the ground falls a whole step (`step`, the game's LIP_MIN_DROP, the least fall it draws a ledge's lip over) from the
    ledge cell's middle to the middle of the cell it is jumped onto, but less than a step across the jump edge where the game's face stands: the
    step lies outside the face quads (before or after them), so the face stands on a near-level strip with no lip. A fall under a step in all is a
    gentle slope, which R24 does not read as a ledge: not this."""
    whole = sample(res, grid, x, z) - sample(res, grid, x + d[0], z + d[1])
    at_edge = sample(res, grid, x + d[0] * 0.25, z + d[1] * 0.25) - sample(res, grid, x + d[0] * 0.75, z + d[1] * 0.75)
    return whole >= step and at_edge < step


def town(fm):
    """D-740: FireRed's own map type says a town: its one-way ledges are short pieces in the streets, never a step of the whole map."""
    return fm.get('map_type') == 'MAP_TYPE_TOWN'


def model_steps(grid, res, x, z, d, least=0.0):
    """#755 under R24: the model's ground has its own ledge at ledge cell (x, z) (jumped toward d) when the ground falls from where one stands
    before the jump (the upper cell's centre) to where one lands (the foot cell's centre): `ledge_stepped`'s rule, no number, over the whole
    line one crosses. Asked only of a cell `ledge_stepped` passed over (the ground does not fall from the ledge cell's middle to the landing
    cell's), so the fall it finds lies before the ledge cell's middle: Cerulean's model steps a quarter cell inside the upper cell. A plain
    slope falls across the jump itself as well, so it is the model's step already by `ledge_stepped` and never reaches here."""
    return sample(res, grid, x - d[0], z - d[1]) > sample(res, grid, x + d[0], z + d[1]) + least


CLIFF_MATERIAL = 'cliff'      # Let's Go's cliff pieces wear materials named cliff01_com_..., cliff02_com_..., cliff03_com_...


def covered_ledge_cells(ledges, cliff_centres):
    """The ledge cells a Let's Go cliff piece lies over (BUG-247379e8): `ledges` is [(x, z, d)] (a map's cells with a jump behaviour) and
    `cliff_centres` the (x, z) middles, in tiles, of the triangles of cliff material of the map's scenes. A cell is covered when one such
    middle falls inside it (the cell (x, z) holds x <= cx < x + 1 and z <= cz < z + 1, as world_fit's cells do). Returns [[x, z]] sorted: the
    cells where the game must not draw its own cliff face over Let's Go's piece. A cell that is no ledge is never listed."""
    inside = {(int(cx // 1), int(cz // 1)) for cx, cz in cliff_centres}
    return sorted([x, z] for x, z, _ in ledges if (x, z) in inside)


SPAN_TOLERANCE = 0.1    # tiles: how far short of the upper or the lower ground a piece may stop and still be the drop


def spanning_ledge_cells(ledges, cliff_tris, ground, tolerance=SPAN_TOLERANCE):
    """The ledge cells where a Let's Go cliff piece IS the drop (BUG-247379e8): `ledges` is [(x, z, d)], `cliff_tris` the triangles ([(x, y, z)] * 3,
    tiles) of cliff material of the map's scenes, `ground(x, z)` the height file's own ground. A cell's jump zone runs from its middle to the middle of
    the cell it is jumped onto (cells are centred on whole coordinates: it spans half a cell either side, across the jump). A cell is listed when
    the cliff triangles whose middles lie in its zone reach from the upper ground (at the cell's middle) down to the lower (at the landing cell's
    middle), each within `tolerance`: a piece that lies in the cell but stops short of the drop is not the drop, and the game draws its own face
    there. Returns [[x, z]] sorted, each once."""
    out = []
    for x, z, d in ledges:
        upper, lower = ground(x, z), ground(x + d[0], z + d[1])
        top, bottom = None, None
        for tri in cliff_tris:
            cx, cz = sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3
            along = (cx - x) * d[0] + (cz - z) * d[1]
            across = abs((cx - x) * d[1]) + abs((cz - z) * d[0])
            if 0.0 <= along <= 1.0 and across <= 0.5:
                ys = [v[1] for v in tri]
                top = max(ys) if top is None else max(top, max(ys))
                bottom = min(ys) if bottom is None else min(bottom, min(ys))
        if top is not None and top >= upper - tolerance and bottom <= lower + tolerance:
            out.append([x, z])
    return sorted(out)


def one_bank(ledges, covered):
    """A ledge row has ONE bank (ledge-slabs, 12-21): `ledges` is [(x, z, d)] (ledge_cells), `covered` the cells a Let's Go cliff piece is the drop of
    (spanning_ledge_cells). A run is the cells of one drop side by side. Where the piece gives the drop on most of a run's cells (more than half) it is
    drawn alone: every cell of the run, its ends included, is covered (the game draws no face and no lip there). Where it does not, the game's face is
    drawn alone and the piece is cut from the run: its covered cells are returned as `cut`. -> (covered cells as sorted [[x, z]], cut cells as sorted [[x, z]])."""
    have = {tuple(c) for c in covered}
    runs = {}
    for x, z, d in ledges:
        runs.setdefault((tuple(d), z if d[1] else x), []).append((x, z))
    whole, cut = set(), set()
    for (d, _), cells in runs.items():
        cells.sort(key=lambda c: c[0] if d[1] else c[1])
        along = lambda c: c[0] if d[1] else c[1]
        stretch = [cells[0]]
        for c in cells[1:] + [None]:
            if c is not None and along(c) == along(stretch[-1]) + 1:
                stretch.append(c)
                continue
            n = sum(1 for s in stretch if s in have)
            if n * 2 > len(stretch):
                whole.update(stretch)
            else:
                cut.update(s for s in stretch if s in have)
            stretch = [c] if c is not None else []
    return sorted([x, z] for x, z in whole), sorted([x, z] for x, z in cut)


CAP_TOL = 0.3        # tiles: how far a cap's corner may stand outside the row's cells and still be inside them (a Let's Go piece is not cut to the cell line)
CAP_SPARE = 0.1      # tiles: how far a cap's top may stand over the ledge's own upper ground
WEDGE_MAX = 4.0      # tiles: the longest piece that is a wedge, not a wall: a bank's end is no longer than this
WEDGE_NEAR = 0.3     # tiles: a piece with another piece's corner this near its end is joined to it there (a wall meets a wall)


def game_runs(ledges, covered):
    """The runs (cells side by side, one drop) `one_bank` leaves to the game's face: [(d, [(x, z)...] in order)]."""
    have = {tuple(c) for c in covered}
    runs = {}
    for x, z, d in ledges:
        runs.setdefault((tuple(d), z if d[1] else x), []).append((x, z))
    out = []
    for (d, _), row in runs.items():
        along = (lambda c: c[0]) if d[1] else (lambda c: c[1])
        row.sort(key=along)
        stretch = [row[0]]
        for c in row[1:] + [None]:
            if c is not None and along(c) == along(stretch[-1]) + 1:
                stretch.append(c)
                continue
            if sum(1 for s in stretch if s in have) * 2 <= len(stretch):
                out.append((d, stretch))
            stretch = [c] if c is not None else []
    return out


def pieces_of(tris):
    """Cliff triangles ([(x, y, z)] * 3) joined into whole pieces by the places they share (a corner at the same point, to a thousandth of a tile): [[triangle index]]."""
    parent = list(range(len(tris)))

    def find(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a
    seen = {}
    for k, tri in enumerate(tris):
        for v in tri:
            key = (round(v[0], 3), round(v[1], 3), round(v[2], 3))
            if key in seen:
                parent[find(k)] = find(seen[key])
            else:
                seen[key] = k
    groups = {}
    for k in range(len(tris)):
        groups.setdefault(find(k), []).append(k)
    return sorted(groups.values())


def open_end_falls(piece, pieces, tris, ground, ax, low, spare=CAP_SPARE, near=WEDGE_NEAR):
    """A wedge: the end of the piece AWAY from the row (the low end along axis `ax`, 0 for x and 2 for z, when `low`, else the high end; a tenth and a half of a tile deep)
    has no corner of any OTHER piece within `near` of it, and its top there runs down to the ground (`ground(x, z)` at that end, `spare` to spare). A wall ends in a corner
    or meets another wall, or stands up where it ends."""
    pts = [v for k in piece for v in tris[k]]
    edge = min(v[ax] for v in pts) if low else max(v[ax] for v in pts)
    end = [v for v in pts if abs(v[ax] - edge) <= 0.15]
    mine = set(piece)
    if any((o[0] - v[0]) ** 2 + (o[2] - v[2]) ** 2 <= near * near for k in range(len(tris)) if k not in mine for o in tris[k] for v in end):
        return False
    cx, cz = sum(v[0] for v in end) / len(end), sum(v[2] for v in end) / len(end)
    return max(v[1] for v in end) <= ground(cx, cz) + spare


def end_caps(tris, ledges, covered, ground, tol=CAP_TOL, spare=CAP_SPARE):
    """ledge-ends-torn: the end caps of the model's bank beside a row the game's face is alone on. A piece (`pieces_of`) is an end cap when ALL of it lies in the row's
    own cells and the one cell past each end of the row (the drop's own width, `tol` to spare) AND its top is no higher than the ledge's upper ground there (`ground(x, z)`
    at the run's end cell next to it, `spare` to spare) AND some of it lies in a cell past an end (`end_cut_zones`). A wall runs on past that cell or stands higher: it
    stays whole. -> [(x0, x1, z0, z1, size, outside)]: the box of each cap piece (size its longer side, outside how far it stands past the row's cells), for the importer to take whole."""
    caps = []
    pieces = pieces_of(tris)
    for d, run in game_runs(ledges, covered):
        row_axis = (1, 0) if d[1] else (0, 1)
        r = [c[0] * row_axis[0] + c[1] * row_axis[1] for c in run]
        lo_r, hi_r = min(r) - 1.5 - tol, max(r) + 1.5 + tol
        dc = run[0][0] * d[0] + run[0][1] * d[1]
        lo_d, hi_d = dc - 0.5 - tol, dc + 1.0 + tol
        ends = [(run[0], r[0] - 1), (run[-1], r[-1] + 1)]
        for piece in pieces:
            pts = [v for k in piece for v in tris[k]]
            rs = [v[0] * row_axis[0] + v[2] * row_axis[1] for v in pts]
            ds = [v[0] * d[0] + v[2] * d[1] for v in pts]
            inside = not (min(rs) < lo_r or max(rs) > hi_r or min(ds) < lo_d or max(ds) > hi_d)
            if not inside and (max(rs) - min(rs) > WEDGE_MAX or max(rs) - min(rs) < max(ds) - min(ds)):      # a wedge lies along the row, no longer than a bank's end
                continue
            mids = [(sum(v[0] for v in tris[k]) / 3, sum(v[2] for v in tris[k]) / 3) for k in piece]
            for edge, beyond in ends:
                if any(abs((m[0] * row_axis[0] + m[1] * row_axis[1]) - beyond) <= 0.5 and lo_d <= m[0] * d[0] + m[1] * d[1] <= hi_d for m in mids):
                    if (max(v[1] for v in pts) <= ground(edge[0], edge[1]) + spare) if inside else open_end_falls(piece, pieces, tris, ground, 0 if d[1] else 2, beyond < r[0], spare):
                        xs, zs = [v[0] for v in pts], [v[2] for v in pts]
                        caps.append((min(xs), max(xs), min(zs), max(zs), max(max(xs) - min(xs), max(zs) - min(zs)), max(min(r) - 0.5 - min(rs), max(rs) - max(r) - 0.5, 0)))
                    break
    return sorted(set(caps))


def in_cut_zone(zones, x, z):
    """Whether the point (x, z) lies in the jump zone of one of `zones` [(x, z, d)] (as spanning_ledge_cells reads it: from the cell's middle to the middle of the cell
    it is jumped onto, half a cell either side)."""
    for cx, cz, d in zones:
        along = (x - cx) * d[0] + (z - cz) * d[1]
        across = abs((x - cx) * d[1]) + abs((z - cz) * d[0])
        if 0.0 <= along <= 1.0 and across <= 0.5:
            return True
    return False
