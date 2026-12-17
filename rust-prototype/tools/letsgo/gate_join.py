"""BUG-70e70b97 (design ROUTE16-GATE-REVIEW, rules G1-G6): the mirror join. Where one FireRed building has two doors on opposite sides (Route 16's gates, Route 18's)
and Let's Go's model of it is shorter than FireRed's, the building is drawn once from each door at one scale and both copies are clipped at the plane
half way between FireRed's two door faces, so the halves meet edge to edge. Pure rules here; import_letsgo_field.join_plan does the placing."""
import math

OPPOSITE = {'left': 'right', 'right': 'left', 'up': 'down', 'down': 'up'}
AXIS = {'left': 0, 'right': 0, 'up': 2, 'down': 2}      # the axis the door faces along (x, z)
CENTRE_TOL = 0.05      # G1: the two doors' centres agree across that axis within this (tile units)
SEAM_TOL = 0.02      # G6 (b)
SEAM_SHARE = 1.0
MIRROR_SHARE = 0.95      # G6 (a)
PORCH_SCALE = 0.81      # under it the join runs through the porch zone: logged, the still decides


def twin_doors(own_a, own_b):
    """G1: two own doors (model record, door) of ONE model whose openings are opposite along one axis and whose centres agree across it."""
    (ra, da), (rb, db) = own_a, own_b
    if ra is not rb or da is db or da.get('opening') not in OPPOSITE or OPPOSITE[da['opening']] != db.get('opening'):
        return False
    across = 1 - (AXIS[da['opening']] // 2)      # centre index across the door axis: 0 = x, 1 = z (a centre is (x, z))
    return abs(da['centre'][across] - db['centre'][across]) <= CENTRE_TOL


def sealed_cells(fm, cells_a, cells_b, behaviours=()):
    """G2: the walkable cells (4-connected components) wholly inside the box strictly between the two entries' cells, touching no map edge and holding no warp,
    sign or person: FireRed's own sealed gatehouse row, free for this building only. `behaviours` is the map's behaviour row (a warp cell is never sealed)."""
    tiles = fm['tiles']
    w, h = len(tiles[0]), len(tiles)
    ca, cb = {tuple(c) for c in cells_a}, {tuple(c) for c in cells_b}
    xs, zs = [c[0] for c in ca | cb], [c[1] for c in ca | cb]
    x0, x1, z0, z1 = min(xs), max(xs), min(zs), max(zs)
    # the box: strictly between the entries along the axis they are apart on, the entries' own rows across it
    if x1 - x0 >= z1 - z0:
        box = lambda c: x0 < c[0] < x1 and z0 <= c[1] <= z1
    else:
        box = lambda c: z0 < c[1] < z1 and x0 <= c[0] <= x1
    marked = {tuple(s.get('at', ())) for s in fm.get('signs', [])} | {tuple(n.get('at', ())) for n in fm.get('npcs', [])} | {tuple(p['at']) for p in fm.get('warps', [])}
    walk = lambda x, z: 0 <= x < w and 0 <= z < h and tiles[z][x] not in 'XW'
    seen, out = set(), []
    for z in range(h):
        for x in range(w):
            if (x, z) in seen or not walk(x, z):
                continue
            comp, todo = {(x, z)}, [(x, z)]
            seen.add((x, z))
            while todo:
                cx, cz = todo.pop()
                for n in ((cx + 1, cz), (cx - 1, cz), (cx, cz + 1), (cx, cz - 1)):
                    if n not in comp and walk(*n):
                        comp.add(n)
                        seen.add(n)
                        todo.append(n)
            edge = any(c[0] in (0, w - 1) or c[1] in (0, h - 1) for c in comp)
            if not edge and not (comp & (ca | cb)) and all(box(c) for c in comp) and not comp & marked:
                out += sorted(comp)
    return out


def plane_of(face_a, face_b, axis):
    """G4: the plane half way between FireRed's two door faces (x or z by `axis`), and the side each entry keeps ('low' for the one with the lower face)."""
    lo, hi = (0, 1) if face_a[axis] <= face_b[axis] else (1, 0)
    return (face_a[axis] + face_b[axis]) / 2.0, ('low', 'high') if lo == 0 else ('high', 'low')


def cell_kept(cell, axis, plane, keep):
    """Whether a cell (its border at k + 0.5) has any of its width on the kept side of the plane."""
    c = cell[0] if axis == 0 else cell[1]
    return c - 0.5 < plane - 1e-6 if keep == 'low' else c + 0.5 > plane + 1e-6


def common_fit(pa, pb, dy_tol=0.03):
    """G3: whether the two copies' fits (place_building's, forced to one scale and axes) are ONE fit: both fit, neither covers a cell or is cut by pieces, the same
    scale and axes, lifts within `dy_tol` = 0.03 (a sink that small at a door is not seen; else one copy would float or sink more). Returns the pair with the LOWER lift shared, or None."""
    if pa is None or pb is None or pa['cells'] or pb['cells'] or pa.get('cut') or pb.get('cut'):
        return None
    if pa['scale'] != pb['scale'] or tuple(pa.get('axis') or (1.0, 1.0)) != tuple(pb.get('axis') or (1.0, 1.0)) or abs(pa['dy'] - pb['dy']) > dy_tol:
        return None
    dy = min(pa['dy'], pb['dy'])
    return dict(pa, dy=dy), dict(pb, dy=dy)
