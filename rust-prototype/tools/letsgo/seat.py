"""0.18.0 (C39 floating scenery, C44 broken fences): how far each object of an area model moves up or down to stand on the fitted ground.

An object is the vertices joined by faces (gf2glb.mesh_parts). A tree's trunk and its crown, a fence's posts and its rails, are often
objects of their own, and each moved by the ground change under its own middle: on a slope the crown parted from its trunk and a rail from
its posts. The rule here: the parts of one thing (boxes that overlap on the ground and touch in height) move together, by the change under
the middle of the lowest of them (its foot); a long fence object (longer than it is high) is raised by the change under each end and
laid between them, so its rails join the posts at the ends and its posts stay upright (the move is only ever vertical). Pure: boxes in model
units (x0, x1, z0, z1, y0, y1), `lift(x, z)` the ground change at a point.
"""

TOUCH = 0.05  # tiles: parts one above the other with no more than this between are one thing


def groups(boxes, gap):
    """Union of the boxes that overlap on the ground and touch in height (within `gap`): a list of lists of indexes."""
    n = len(boxes)
    parent = list(range(n))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i
    for i in range(n):
        a = boxes[i]
        for j in range(i + 1, n):
            b = boxes[j]
            if a[0] <= b[1] and b[0] <= a[1] and a[2] <= b[3] and b[2] <= a[3] and a[4] <= b[5] + gap and b[4] <= a[5] + gap:
                parent[find(j)] = find(i)
    out = {}
    for i in range(n):
        out.setdefault(find(i), []).append(i)
    return list(out.values())


def is_run(box):
    """A fence object that is longer than it is high: rails (with their posts), not a lone post."""
    return max(box[1] - box[0], box[3] - box[2]) > box[5] - box[4]


def seat(boxes, fence, lift, gap=5.0):
    """(dy, runs): the vertical move of each object (model units), and for each long fence object i its (axis, lo, hi, dy at lo, dy at hi),
    axis 0 along x, 1 along z: a vertex of it moves by dy interpolated along that axis."""
    dy = [0.0] * len(boxes)
    runs = {}
    loose = [i for i in range(len(boxes)) if not (fence[i] and is_run(boxes[i]))]
    for i in range(len(boxes)):
        if fence[i] and is_run(boxes[i]):
            x0, x1, z0, z1, _, _ = boxes[i]
            axis = 0 if x1 - x0 >= z1 - z0 else 1
            lo, hi = (x0, x1) if axis == 0 else (z0, z1)
            mid = (z0 + z1) / 2 if axis == 0 else (x0 + x1) / 2
            at = (lambda t: lift(t, mid)) if axis == 0 else (lambda t: lift(mid, t))
            runs[i] = (axis, lo, hi, at(lo), at(hi))
            dy[i] = (runs[i][3] + runs[i][4]) / 2
    sub = [boxes[i] for i in loose]
    for g in groups(sub, gap):
        members = [loose[k] for k in g]
        foot = min(members, key=lambda i: boxes[i][4])
        b = boxes[foot]
        d = lift((b[0] + b[1]) / 2, (b[2] + b[3]) / 2)
        for i in members:
            if fence[i]:
                d_i = lift((boxes[i][0] + boxes[i][1]) / 2, (boxes[i][2] + boxes[i][3]) / 2)  # a lone post stands on its own ground
            else:
                d_i = d
            dy[i] = d_i
    return dy, runs


def vertex_dy(i, x, z, dy, runs):
    """The move of a vertex of object i at (x, z): the object's own, or along a long fence object's run."""
    if i not in runs:
        return dy[i]
    axis, lo, hi, d0, d1 = runs[i]
    t = (x if axis == 0 else z)
    k = 0.0 if hi <= lo else min(1.0, max(0.0, (t - lo) / (hi - lo)))
    return d0 + (d1 - d0) * k


def gap(root):
    """TOUCH in model units: `root` is (tx, tz, scale) with scale the tiles to a model unit (None: model units are tiles)."""
    return TOUCH / root[2] if root and root[2] else TOUCH
