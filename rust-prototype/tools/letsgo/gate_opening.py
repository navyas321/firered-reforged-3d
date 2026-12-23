"""CAVE-GATE-OPEN-1221: nothing of the ground or the cliffs stands inside a cave gate's opening.

An outdoor cave's way in is a stone gate (two posts and a lintel) in a hill. FireRed's door cell is the cell in front of it; the player walks in
between the posts. Let's Go's own hill can run straight through that opening (Route 10's north gate: the model's cliff steps and grass climb from the
door cell to the lintel's height), so the posts frame a hillside and no dark mouth. The rule: from the door cell's outer edge back to the gate's back,
between the inner faces of the posts, no triangle of the model's ground or cliffs stands above the floor one walks in on.

Pure functions on triangles in tile units ((x, y, z) points); the importer calls them with the placed gate's triangles and the door cell's ground."""

MB_CAVE_DOOR = 0x60
OUTWARD = {'up': (0, -1), 'down': (0, 1), 'left': (-1, 0), 'right': (1, 0)}      # the way a door of each opening faces, in (x, z)
POST_BAND = 0.5        # the posts' inner faces are read on the stretch this far above the gate's lowest point and up to the lintel
ABOVE_FLOOR = 0.5      # a piece whose middle stands no higher than this over the floor at the door cell is the floor (a step of the model's ground, a lip): it stays
RISE = 0.15           # and the floor may climb this much per tile going in (a sloped floor stays)
BACK_KEPT = 1.0       # the last tile before the gate's back is the mouth's own back wall, in the model's hill: it stays whole (Route 10's south mouth)
FLAT = 0.02          # a face whose points differ by less than this across the opening is a face of a post
STEEP = 0.3            # a triangle whose normal's vertical part is below this is a wall (a post's face)


def _normal_y(tri):
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = tri
    ux, uy, uz = bx - ax, by - ay, bz - az
    vx, vy, vz = cx - ax, cy - ay, cz - az
    nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
    length = (nx * nx + ny * ny + nz * nz) ** 0.5
    return abs(ny) / length if length else 1.0


def covered_cells(tris, tiles, keep=()):
    """stones-before-door (BUG-39d0632d): the blocked cells under a gate's own posts and walls: those whose middle lies within the placed gate's triangles (seen from
    above). `tiles`: FireRed's rows of the map; `keep`: the cells FireRed stands a tree or a sign on, which keep their thing (R15). The gate covers them: no filler, no stone and no made rock mass stands there."""
    xs = [v[0] for t in tris for v in t]
    zs = [v[2] for t in tris for v in t]
    if not xs:
        return set()
    return {(x, z) for z, row in enumerate(tiles) for x, c in enumerate(row) if c == 'X' and min(xs) <= x <= max(xs) and min(zs) <= z <= max(zs)} - set(keep)


def cover_gate_cells(heights, cells):
    """The gate covers `cells`: full cover, no fill on them, listed as `gate_cells` (write_walls leaves them out of <map>_walls.json)."""
    if not cells:
        return
    for x, z in cells:
        heights['cover'][z][x] = 1.0
    heights['fill'] = [f for f in heights['fill'] if tuple(f['cell']) not in cells]
    heights['gate_cells'] = [list(c) for c in sorted(cells)]


def placed(tris, src, dst, k, dy, kx=1.0, kz=1.0):
    """The triangles of a gate's parts where the gate is placed, height and all: `dy` is the placement's lift. (BUG-566bf2ad: without it a gate high on its hill had
    its triangles at the model's own height, so its black mouth was stood under the floor and the sky showed through the doorway.)"""
    return [tuple((dst[0] + k * kx * (v[0] - src[0]), k * v[1] + dy, dst[1] + k * kz * (v[2] - src[1])) for v in tri) for tri in tris]


def opening_of(tris, at, opening):
    """The opening of a gate drawn by `tris` for the door cell `at` (x, z) whose door faces `opening` ('down', 'up', 'left', 'right'), or None when the
    triangles hold no two posts either side of the door: {'lat': (low, high), 'depth': (low, high), 'axis': 0 or 2} where `axis` is the coordinate the
    door faces along (2 for down and up, 0 for left and right), `lat` is the span between the posts' inner faces on the other coordinate and `depth`
    runs from the gate's back to the door cell's outer edge, both in tile units."""
    ox, oz = OUTWARD[opening]
    axis = 2 if oz else 0
    lat_i = 0 if axis == 2 else 2
    sign = oz if oz else ox
    tris = list(tris)
    if not tris:
        return None
    base = min(v[1] for t in tris for v in t)
    centre = at[0] if lat_i == 0 else at[1]
    left, right = [], []
    for t in tris:
        lo, hi = min(v[1] for v in t), max(v[1] for v in t)
        if _normal_y(t) >= STEEP or lo > base + POST_BAND or hi < base + POST_BAND:
            continue      # only a wall that stands across the band above the floor lip: a post's face
        side = [v[lat_i] for v in t]
        if max(side) - min(side) > FLAT:
            continue      # a face of a post lies in one plane across the opening (a back wall's triangles run along it)
        (left if side[0] < centre else right).append(side[0])
    if not left or not right:
        return None
    lat = (max(left), min(right))
    if lat[1] - lat[0] <= 0:
        return None
    along = [v[axis] for t in tris for v in t]
    back = min(along) if sign > 0 else max(along)
    front = (at[0] if axis == 0 else at[1]) + 0.5 * sign
    inner = back + BACK_KEPT * sign      # (the back is the low end for a door facing +, the high end for one facing -)
    foot = (min(v[lat_i] for t in tris for v in t), max(v[lat_i] for t in tris for v in t))      # the whole gate, post to post outside
    return dict(lat=lat, depth=(min(inner, front), max(inner, front)), axis=axis, front=front, sign=sign, foot=foot)


def inside(op, x, z):
    """Whether the point (x, z) lies between the posts and from the door cell's outer edge to a tile short of the gate's back."""
    lat_v, depth_v = (x, z) if op['axis'] == 2 else (z, x)
    return op['lat'][0] <= lat_v <= op['lat'][1] and op['depth'][0] <= depth_v <= op['depth'][1]


def goes(op, floor, x, y, z):
    """Whether a triangle of the ground or the cliffs whose middle is (x, y, z) stands in the opening above its floor and so goes: `floor` is the ground
    at the door cell; the floor may stand ABOVE_FLOOR over it and climb RISE per tile going in from the door cell's outer edge."""
    if not inside(op, x, z):
        return False
    depth_v = z if op['axis'] == 2 else x
    going_in = max(0.0, (op['front'] - depth_v) * op['sign'])
    return y > floor + ABOVE_FLOOR + RISE * going_in


def samples_of(op, res):
    """The height-grid samples (i, j) whose middle lies in the opening: sample (i, j) is at ((i + 0.5)/res - 0.5, (j + 0.5)/res - 0.5) tile units."""
    lat_i = 0 if op['axis'] == 2 else 1
    out = []
    x0, x1 = (op['lat'] if op['axis'] == 2 else op['depth'])
    z0, z1 = (op['depth'] if op['axis'] == 2 else op['lat'])
    for j in range(int((z0 + 0.5) * res) - 1, int((z1 + 0.5) * res) + 2):
        for i in range(int((x0 + 0.5) * res) - 1, int((x1 + 0.5) * res) + 2):
            if inside(op, (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5):
                out.append((i, j))
    return out


def floorless(op, res, has_floor):
    """The samples of the opening with no floor: `has_floor(x, z)` says whether a piece (the model's, a fill, the gate's own) stands within ABOVE_FLOOR of the door
    cell's ground at the point. These are given the door cell's ground (the gate's floor carried in to the kept tile); a sample with a floor is left as it is."""
    return [(i, j) for i, j in samples_of(op, res) if not has_floor((i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5)]


def lay_floor(mark, grid, op, floor, res, has_floor):
    """The floorless samples of the opening (`floorless`) are given the door cell's ground: the grid there is `floor` and the sample joins `mark` (the
    holes the game draws its own ground over; the model's ground is cut along the mark). Changes `mark` and `grid` in place; returns the set of samples.
    The floor is laid out to the gate's outer faces (`foot`), not only between the posts: a hole beside them ended in a stair of quarter tiles
    (ledge-stepped-edges); run on under the posts, its edge is hidden in the gate's own walls."""
    def floored(x, z):
        i, j = int(round((x + 0.5) * res - 0.5)), int(round((z + 0.5) * res - 0.5))
        y = grid[j][i] if 0 <= j < len(grid) and 0 <= i < len(grid[j]) else floor
        return has_floor(x, z) and not goes(op, floor, x, y, z)      # the hill this rule drops is no floor: its samples get the door cell's

    laid = set(floorless(dict(op, lat=op.get('foot', op['lat'])), res, floored))
    for i, j in laid:
        if 0 <= j < len(mark) and 0 <= i < len(mark[j]):
            mark[j][i] = True
            grid[j][i] = floor
    return {(i, j) for i, j in laid if 0 <= j < len(mark) and 0 <= i < len(mark[j])}


DARK = 'dark_inside'      # the material of the dark inside (scene_ground.dark_pocket): the black of Route 10's south mouth


def dark_sheet(op, floor, top, door):
    """The way in of every cave gate is FireRed's black doorway: a flat black sheet from post to post and from `floor` up to `top` (the lintel), standing just
    behind the arch: on the inner edge of the door cell `door` (x, z), kept within the gate's depth. A sheet at the back of the gate let the hillside's faces
    and grass lip show in the mouth (Route 10, BUG-7641b5a8). {'a', 'b': its two ends (x, z) in tile units, 'y0', 'y1'}."""
    along = 0 if op['axis'] == 0 else 1      # the coordinate of `door` the way in runs along
    plane = min(max(door[along] - 0.5 * op['sign'], op['depth'][0]), op['depth'][1])
    ends = [(op['lat'][k], plane) if op['axis'] == 2 else (plane, op['lat'][k]) for k in (0, 1)]
    return dict(a=ends[0], b=ends[1], y0=floor, y1=top)


NOTCH_HIGH = 1.6      # a doorway with no gate: as high as the hero is tall and a little over
NOTCH_DEEP = 1.0      # and the rock is cleared this far behind the door cell


def notch(fm, cell):
    """V10 (BUG-ba8e76dc): the opening record (opening_of's shape) of a cave door FireRed cuts into its rock with no gate of Let's Go on it: the door cell `cell`
    (MB_CAVE_DOOR) walled on three sides, facing the one side one walks in from; None for any other cell."""
    x, z = cell
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    behaviours = fm.get('behaviors') or []
    if len(behaviours) != w * h or behaviours[z * w + x] != MB_CAVE_DOOR:
        return None
    open_sides = [(dx, dz) for dx, dz in OUTWARD.values() if 0 <= x + dx < w and 0 <= z + dz < h and fm['tiles'][z + dz][x + dx] != '#']
    if len(open_sides) != 1:
        return None
    ox, oz = open_sides[0]
    axis, sign = (2, oz) if oz else (0, ox)
    at, across = (z, x) if axis == 2 else (x, z)
    front, back = at + 0.5 * sign, at - (0.5 + NOTCH_DEEP) * sign
    return dict(lat=(across - 0.5, across + 0.5), depth=(min(front, back), max(front, back)), axis=axis, front=front, sign=sign)


UNDER_ROOF = 0.15      # with no lintel underside in the file the sheet stops this far under the gate's top


def roof_underside(tris, op, floor, top):
    """Where the dark sheet ends: the underside of the lintel (the lowest point of a triangle of the gate that spans over the opening between the posts and
    well above the floor) where the file has one, else `UNDER_ROOF` under `top`, so the sheet's edge never shows on or above the roof slab."""
    lat_i = 0 if op['axis'] == 2 else 2
    lo, hi = op['lat']
    over = [min(v[1] for v in t) for t in tris if max(v[lat_i] for v in t) > lo + 1e-6 and min(v[lat_i] for v in t) < hi - 1e-6 and min(v[1] for v in t) > floor + 0.5]
    return min(over) if over else top - UNDER_ROOF


def dirt_rows(rows, laid, cols, nrows):
    """hole-picture: the picture rows of the hole samples ('0' to '9' soil weight, '.' none; None when no hole had one) with the samples the gate's floor was laid on
    (`lay_floor`) at 9, dirt. `cols` x `nrows` is the grid's size. No laid sample: the rows as they are."""
    if not laid:
        return rows
    out = [list(r) for r in rows] if rows is not None else [['.'] * cols for _ in range(nrows)]
    for i, j in laid:
        if 0 <= j < len(out) and 0 <= i < len(out[j]):
            out[j][i] = '9'
    return [''.join(r) for r in out]
