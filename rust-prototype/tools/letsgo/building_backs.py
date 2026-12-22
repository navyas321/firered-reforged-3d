"""BUILDING-BACKS-1221 (card condo-safari-front): a back way in (an arrow warp) of a building whose host stops short of the face the arrow walks into.

B1: the way in is SHORT when the host's nearest wall stands more than SHORT_GAP from the face. B2: the host's own parts, unscaled, are carried back to the face
(one copy moved by the gap, then copies moved by gap - w, gap - 2w, ... while the move is over the host's depth w) and each is cut at the plane of the host's rear
wall, keeping the side toward the face. Pure geometry on glb files: the caller supplies `make_piece(move)`, which writes the host's parts moved `move` toward
the face (the importer's convert_pl with its destination moved) and returns the path."""
import scene_ground

SHORT_GAP = 0.5      # a wall this near the face is "there": today's four good openings are at 0.04 or less, the bad ones at 1.30 or more

_STEP = {'down': (0, 1), 'up': (0, -1), 'left': (-1, 0), 'right': (1, 0)}


def along(side):
    """(axis index into (x, y, z), sign) of the way the arrow walks: down = +z, up = -z, left = -x, right = +x."""
    dx, dz = _STEP[side]
    return (0, dx) if dx else (2, dz)


def host_extent(host_glb, face, side):
    """(gap, rear, depth): the host's nearest wall's plane along `side` (tile coordinate), its distance from `face` toward the host, and its depth along `side`.
    The host's own triangles (scene_ground.world_tris) decide, not its box: a box holds eaves."""
    axis, sign = along(side)
    cs = [sign * v[axis] for t in scene_ground.world_tris(host_glb) for v in t]
    near, far = min(cs), max(cs)
    return near - sign * face[axis // 2], sign * near, far - near


def wall_at(host_glb, face, into, floor, half=0.4):
    """BUG-9580f001 (door-slab-loose): how far behind `face` (x, z) the host's own wall stands at a door's height, along `into` (the unit step into the building),
    within `half` of the face's middle along the wall: an eave over it and a step at its foot are no wall. 0 where nothing stands there."""
    ax, az = into

    def clip(poly, value, bound, below):
        out = []
        for i, a in enumerate(poly):
            b = poly[(i + 1) % len(poly)]
            va, vb = value(a), value(b)
            ina, inb = (va <= bound, vb <= bound) if below else (va >= bound, vb >= bound)
            if ina:
                out.append(a)
            if ina != inb:
                t = (bound - va) / (vb - va)
                out.append(tuple(p + (q - p) * t for p, q in zip(a, b)))
        return out
    across = lambda v: (v[0] - face[0]) * -az + (v[2] - face[1]) * ax
    near = []
    for tri in scene_ground.world_tris(host_glb):
        poly = list(tri)
        for value, bound, below in ((across, -half, False), (across, half, True), (lambda v: v[1], floor + 0.3, False), (lambda v: v[1], floor + 1.2, True)):
            poly = clip(poly, value, bound, below) if poly else poly
        near += [(v[0] - face[0]) * ax + (v[2] - face[1]) * az for v in poly]
    return min(near) if near else 0.0


def spans(host_glb, face, side):
    """route16-black-panels: whether the host stands in the row (or column) the way in is on. A building of the same room that stands beside that
    row has no wall there to open: a frame and a dark inside drawn for it stood alone on the grass (Route 16's south gate, the north one as host)."""
    axis, _ = along(side)
    cs = [v[2 - axis] for t in scene_ground.world_tris(host_glb) for v in t]
    at = face[1 - axis // 2]
    return min(cs) - 0.5 <= at <= max(cs) + 0.5


def is_short(gap):
    return gap > SHORT_GAP


def opening_wanted(gap, back_made):
    """standing-slabs: whether the frame and the dark pocket of a back way in are drawn on its host. A host that stops short of the face (`is_short(gap)`) and got no back
    (`back_made` false: more than 2 walked cells lay under it) leaves them standing alone in front of nothing, a black slab on the way: none is drawn."""
    return back_made or not is_short(gap)


FRAME_ONE_CELL = 1.25      # a doorway frame no wider than this (tiles) is one cell's


def frame_faces(cells, face, frame_width, face_of):
    """celadon-condo-safari-entrance (the Safari Zone centre's way out, two arrow cells wide): the faces a back way in sets its doorway frames on. The kit's frame is one
    cell wide, so a way in of two or more arrow cells takes one frame on each cell's face (`face_of(cell)`) and the dark pocket and the cut wall behind them are
    as wide as the way: one frame at the middle left 0.5 of raw cut wall and dark pocket beside it. A frame wider than a cell, or one cell, keeps the middle `face`."""
    if len(cells) < 2 or frame_width > FRAME_ONE_CELL:
        return [face]
    return [face_of(c_) for c_ in cells]


def moves(gap, depth):
    """The moves toward the face of the pieces: the gap, then gap - depth, ... while the last is over the host's depth (a gap longer than the host takes a whole copy and a slice)."""
    m = gap
    out = [m]
    while m > depth + 1e-9:
        m -= depth
        out.append(m)
    return out


def make_back(host_glb, face, side, make_piece):
    """The pieces of the back, each cut at the host's rear wall plane keeping the side toward the face. Returns (gap, [(move, path)]); [] when the way in is not short.
    The first piece's rear wall lands on the face."""
    gap, rear, depth = host_extent(host_glb, face, side)
    if not is_short(gap):
        return gap, []
    axis, sign = along(side)
    made = []
    for m in moves(gap, depth):
        path = make_piece(m)
        # the plane in tile coordinates: `rear` is sign * coordinate; keep the face side = the side the move came from
        scene_ground.clip_at_plane(path, axis, sign * rear, 'low' if sign > 0 else 'high')
        made.append((m, path))
    return gap, made
