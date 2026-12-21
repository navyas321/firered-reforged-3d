"""Rule F (vp-ground-drop, VP-GROUND-DESIGN section 3; owner D-1287 'All A'): a drop of Let's Go's ground between cells FireRed has on one level moves to
FireRed's own wall, water or ledge. Runs after rule W, before S-31's easing.

A FACE is a drop between two samples a quarter tile apart on walked cells (more than the walk's pop, 0.3). Cut the walked samples at the faces: each part
is a PART. A part that FireRed's own lines close everywhere else (blocked, water and ledge cells, a cell no walk reaches, a map edge no map meets) is a
POCKET; a part with a way out (a border another map meets, a stairs cell, ground the caller keeps such as a bridge deck) is OPEN. A pocket takes the
level of the part it joins, carried on from the face ring by ring through the pocket's own samples; when both parts are pockets the one with fewer samples
gives; two open parts change nothing (FireRed's walk round the open end of a ledge row: S-31 eases it as a slope). A pocket that ends at a ledge row on the
ledge's high side carries its level on across the ledge cell up to the jump edge, so the drop falls on FireRed's ledge and `ledge_stepped` finds it.

Pure Python over samples (res per tile), as walk_ground.py."""
import walk_ground

FACE = 0.3           # the walk's pop (import_letsgo_field.RISER_LIMIT, TERRACE_STEP): two samples a quarter tile apart further apart than this are a face
TOLERANCE = 0.005    # as riser_pairs: the grid is rounded to thousandths
SIDE = {(-1, 0): 'left', (1, 0): 'right', (0, -1): 'up', (0, 1): 'down'}
STEPS = ((1, 0), (-1, 0), (0, 1), (0, -1))


def drop(grid, res, cells, sides=(), ledges=(), stairs=(), own=None, keep=None):
    """Rule F on `grid` (rows of samples, changed in place). `cells`: the walked cells; `sides`: the borders another map meets; `ledges`: [(x, z, d)] of the
    jump cells (d the way each is jumped); `stairs`: the stairs cells; `own(i, j)`: whether the sample is the model's own territory; `keep(i, j)`: samples
    left as they are (a deck). Returns the set of (i, j) whose height changed by more than 0.004."""
    H, W = len(grid), len(grid[0])
    cell = lambda i, j: walk_ground.sample_cell(i, j, res)      # noqa: E731
    ok = lambda i, j: (own is None or own(i, j)) and not (keep is not None and keep(i, j))      # noqa: E731
    live = {(i, j) for j in range(H) for i in range(W) if cell(i, j) in cells and ok(i, j)}
    # the parts: samples joined by every step that is no face
    part, members = {}, []
    for s in sorted(live):
        if s in part:
            continue
        k = len(members)
        part[s] = k
        stack, got = [s], [s]
        while stack:
            i, j = stack.pop()
            for di, dj in STEPS:
                n = (i + di, j + dj)
                if n in live and n not in part and abs(grid[n[1]][n[0]] - grid[j][i]) <= FACE + TOLERANCE:
                    part[n] = k
                    stack.append(n)
                    got.append(n)
        members.append(got)
    faces = [dict() for _ in members]       # per part: {(its sample, the sample across the face): None}
    shut = [True] * len(members)
    for (i, j), k in part.items():
        for di, dj in STEPS:
            n = (i + di, j + dj)
            if n in part:
                if part[n] != k:
                    faces[k][((i, j), n)] = None
            elif not (0 <= n[0] < W and 0 <= n[1] < H):
                if SIDE[(di, dj)] in sides:
                    shut[k] = False
            else:
                c = cell(*n)
                if c in stairs or (c in cells and not ok(*n)):      # a stairs cell leads on; ground the caller keeps (a deck) is a way on
                    shut[k] = False
    # rank: an open part outranks every pocket; of two pockets the bigger (then the later) ranks higher; only a pocket gives, to a higher rank
    rank = [(0 if shut[k] else 1, len(members[k]), min(members[k])) for k in range(len(members))]
    changed = set()
    pockets = [k for k in range(len(members)) if shut[k] and faces[k]]
    for k in sorted(pockets, key=lambda k: rank[k], reverse=True):
        donors = sorted(((-rank[part[n]][0], -rank[part[n]][1], n[1], n[0], s) for (s, n) in faces[k] if rank[part[n]] > rank[k]))
        if not donors:
            continue
        value, front = {}, []
        for _, _, nj, ni, s in donors:
            if s not in value:
                value[s] = grid[nj][ni]
                front.append(s)
        front.sort()
        while front:
            nxt = []
            for (i, j) in front:
                for di, dj in STEPS:
                    n = (i + di, j + dj)
                    if part.get(n) == k and n not in value:
                        value[n] = value[(i, j)]
                        nxt.append(n)
            front = sorted(nxt)
        for (i, j), v in value.items():
            v = round(v, 3)
            if abs(v - grid[j][i]) > 0.004:
                changed.add((i, j))
            grid[j][i] = v
    # a pocket that changed and ends at a ledge row on the ledge's high side carries its level across the ledge cell to the jump edge
    moved = {s for s in changed}
    for x, z, d in ledges:
        i0, j0 = x * res, z * res
        for a in range(res):
            if d[0]:       # jumped along x: the high cell lies behind, one sample row at a time
                src = (i0 - 1 if d[0] > 0 else i0 + res, j0 + a)
                row = [(i0 + b, j0 + a) for b in range(res)]
            else:
                src = (i0 + a, j0 - 1 if d[1] > 0 else j0 + res)
                row = [(i0 + a, j0 + b) for b in range(res)]
            if src in moved and 0 <= src[0] < W and 0 <= src[1] < H:
                for (i, j) in row:
                    if 0 <= i < W and 0 <= j < H:
                        v = grid[src[1]][src[0]]
                        if abs(v - grid[j][i]) > 0.004:
                            changed.add((i, j))
                        grid[j][i] = v
    return changed


def apply(fm, grid, res, cells, own=None, keep=None):
    """`drop` with the map's own sides, ledge cells and stairs cells."""
    import import_letsgo_field as importer
    return drop(grid, res, cells, sides={c['direction'] for c in fm.get('connections') or []}, ledges=importer.ledge_cells(fm),
                stairs=importer.stairs_cells(fm), own=own, keep=keep)
