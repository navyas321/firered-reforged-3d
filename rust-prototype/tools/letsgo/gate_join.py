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
STRETCH_MAX = 1.15      # D-595: a half that stops short of the plane is stretched along the door axis by what it needs, never by more than 15%
PORCH_SCALE = 0.81      # under it the join runs through the porch zone: logged, the still decides


def extent(parts):
    """((x0, x1), (z0, z1)): the box of a building's parts in the model's own units."""
    xs = [v[0] for p in parts for _, tri in p['tris'] for v in tri]
    zs = [v[2] for p in parts for _, tri in p['tris'] for v in tri]
    return (min(xs), max(xs)), (min(zs), max(zs))


def same_building(ext_a, ext_b, tol=0.02):
    """Two models that are the same building (Route 18's two gates, one in each of two area models): the same length and depth."""
    return all(abs((a[1] - a[0]) - (b[1] - b[0])) <= tol for a, b in zip(ext_a, ext_b))


def twin_doors(own_a, own_b, ext_a=None, ext_b=None, one_door_both_ends=False):
    """G1: two own doors (model record, door) whose openings are opposite along one axis and whose centres agree across it: of ONE model (the centres are
    the model's own), or of two models that are the same building (`ext_a`, `ext_b`: their extents; the centres are then read from each building's middle)."""
    (ra, da), (rb, db) = own_a, own_b
    if da is db and one_door_both_ends:
        # a gatehouse of Let's Go with ONE door (Route 16's lower gate) where FireRed's has one at each end: the same door is used from both ends
        # (the entries face opposite ways: the caller reads the second one's opening as the opposite of the door's), the building drawn again mirrored
        return da.get('opening') in OPPOSITE
    if da is db or da.get('opening') not in OPPOSITE or OPPOSITE[da['opening']] != db.get('opening'):
        return False
    across = 1 - (AXIS[da['opening']] // 2)      # centre index across the door axis: 0 = x, 1 = z (a centre is (x, z))
    if ra is rb:
        return abs(da['centre'][across] - db['centre'][across]) <= CENTRE_TOL
    if ext_a is None or ext_b is None or not same_building(ext_a, ext_b):
        return False
    mid = lambda ext: (ext[across][0] + ext[across][1]) / 2.0
    return abs((da['centre'][across] - mid(ext_a)) - (db['centre'][across] - mid(ext_b))) <= CENTRE_TOL


def gate_pair(e, e2):
    """G1: a join is for a GATE, FireRed's gatehouse with a door on each side (entry kind 'gate'); two houses of one model that happen to face each other
    (Route 12's road012_3_00 doorways) are not one building."""
    return e.get('kind') == 'gate' and e2.get('kind') == 'gate'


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


def stretch_needed(face, extent, plane, keep, margin=0.02):
    """BUG-70e70b97 (Route 16's lower gate): the factor along the door axis (about the half's own door face `face`) that makes a half whose far end is at
    `extent` reach past the plane `plane` (by `margin`), or 1.0 when it reaches already; None when it needs more than STRETCH_MAX (or has no reach to scale).
    `keep` is the side the half is kept on: 'low' (it ends at the plane from below) or 'high'."""
    target = plane + margin if keep == 'low' else plane - margin
    reach, need = (extent - face), (target - face)
    if (keep == 'low' and extent > target) or (keep == 'high' and extent < target):
        return 1.0
    if reach * need <= 0 or abs(reach) < 1e-6:
        return None
    s = need / reach
    return s if s <= STRETCH_MAX else None


def plane_of(face_a, face_b, axis):
    """G4: the plane half way between FireRed's two door faces (x or z by `axis`), and the side each entry keeps ('low' for the one with the lower face)."""
    i = axis // 2      # `axis` is the 3D axis (0 = x, 2 = z); a face is an (x, z) pair
    lo, hi = (0, 1) if face_a[i] <= face_b[i] else (1, 0)
    return (face_a[i] + face_b[i]) / 2.0, ('low', 'high') if lo == 0 else ('high', 'low')


def mirror_cell(cell, axis, plane):
    """The cell a cell becomes when the plane `axis` (0 = x, 2 = z) = `plane` is a mirror (cells are centred on whole numbers)."""
    return (int(round(2 * plane - cell[0])), cell[1]) if axis == 0 else (cell[0], int(round(2 * plane - cell[1])))


def cell_kept(cell, axis, plane, keep):
    """Whether a cell (its border at k + 0.5) has any of its width on the kept side of the plane."""
    c = cell[0] if axis == 0 else cell[1]      # axis 0 = x, 2 (or 1) = z
    return c - 0.5 < plane - 1e-6 if keep == 'low' else c + 0.5 > plane + 1e-6


MAX_SLOPE = 0.15      # the floor of a joined building may rise or fall this much per tile between its doors (the ground does)


def common_fit(pa, pb, face_a, face_b, axis, max_slope=MAX_SLOPE):
    """G3: whether the two copies' fits (place_building's, forced to one scale and axes) are ONE fit: both fit, neither covers a cell or is cut by pieces, the same
    scale and axes. Their lifts may differ: the building's floor then follows the ground between its doors, a slope of (lift b - lift a) over the distance between
    the door faces along the door axis, no steeper than `max_slope` per tile. Returns dict(mid, slope): the lift at the middle plane and the slope (per tile
    along the axis), or None."""
    if pa is None or pb is None or pa['cells'] or pb['cells'] or pa.get('cut') or pb.get('cut'):
        return None
    if pa['scale'] != pb['scale'] or tuple(pa.get('axis') or (1.0, 1.0)) != tuple(pb.get('axis') or (1.0, 1.0)):
        return None
    run = face_b[axis // 2] - face_a[axis // 2]
    if run == 0:
        return None
    slope = (pb['dy'] - pa['dy']) / run
    if abs(slope) > max_slope:
        return None
    return dict(mid=(pa['dy'] + pb['dy']) / 2.0, slope=slope)


def mirror_source_ok(pa, free):
    """BUG-70e70b97 (STUB, rule as it stood in make_join's mirror_fit): whether the placement `pa` of the copy drawn from one door can be mirrored for the other."""
    return pa is not None and not pa['cells'] and not pa.get('cut')


def stretch_for_placed(face, extent, plane, keep, scale=1.0):
    """BUG-70e70b97 (STUB): the stretch a half placed at `scale` along the door axis needs to reach the plane (None: over the bound)."""
    return stretch_needed(face, extent, plane, keep)
