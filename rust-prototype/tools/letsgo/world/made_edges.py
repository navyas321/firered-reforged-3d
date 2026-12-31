"""Where a place Let's Go lacks has a cliff, a rocky shore or a fence in FireRed (the zone's `walls`, FORM.md), a straight length of Let's Go's
own is cut from a place that has one and stood along FireRed's run of such cells, not a piece a cell."""
import math
import struct

import gf2glb
from world import tile_clip

REACH = 0.75      # cells: how far a face's middle lies from the length's line


def faced(model, placed, prefix):
    """(every face of the materials whose names begin `prefix` as (mesh, poly, face, middle, lowest y, the way it looks, its corners))."""
    out = []
    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        _, cols = gf2glb.decoded(mesh)
        for k, poly in enumerate(mesh['polys']):
            if not model['materials'][poly['material']]['name'].startswith(prefix):
                continue
            for t in range(0, len(poly['faces']) - 2, 3):
                face = poly['faces'][t:t + 3]
                points = [placed(group['bone'], cols[0][v][:3]) for v in face]
                middle = [sum(p[i] for p in points) / 3 for i in range(3)]
                normals = [placed(group['bone'], cols[1][v][:3], True) for v in face] if 1 in cols else []
                nx, ny, nz = (sum(n[i] for n in normals) for i in range(3)) if normals else (0, 0, 1)
                size = math.hypot(nx, ny, nz) or 1.0
                way = 'south' if nz > 0.7 * size else 'east' if nx > 0.7 * size else None
                out.append((group['mesh'], k, list(face), middle, min(p[1] for p in points), way, points, (nx, ny, nz)))
    return out


def only(model, faces):
    """The model with only `faces` (as faced() gives them) kept."""
    kept = {}
    for mesh, poly, face in (f[:3] for f in faces):
        kept.setdefault((mesh, poly), []).extend(face)
    meshes = [dict(m, polys=[dict(p, faces=kept[i, k]) for k, p in enumerate(m['polys']) if (i, k) in kept]) for i, m in enumerate(model['meshes'])]
    groups = [g for g in model['groups'] if any((g['mesh'], k) in kept for k in range(len(model['meshes'][g['mesh']]['polys'])))]
    return dict(model, meshes=meshes, groups=groups)


COURSE, LIP, SKIRT = 0.5, 0.15, 0.17      # cells: a cliff's course, and what of it keeps its own size: the lip at its top, the grass at its foot


def raised(model, placed, level, height, tall, z_at):
    """The lower course, the one that runs the whole length, of a two-course cliff cut (`placed` as faced() takes it, its lowest y `level`, `height` cells), `tall` cells high: the lip
    and the foot keep their own size and only the rock between them is drawn longer, all of it in front of the face `z_at` it dresses. None for a
    cut of one course."""
    if height < 1.6 * COURSE:
        return None
    every = faced(model, placed, '')
    mine = [f for f in every if max(p[1] for p in f[6]) <= level + COURSE + 0.01]
    if not mine:
        return None
    points = [p for f in mine for p in f[6]]
    base, top = min(p[1] for p in points), max(p[1] for p in points)
    wide = lambda faces: max(p[0] for f in faces for p in f[6]) - min(p[0] for f in faces for p in f[6])
    if wide(mine) < 0.95 * wide(every):      # it would leave gaps along the face
        return None
    if top - base <= SKIRT + LIP:
        return None
    ahead = z_at + 0.05 - max(p[2] for p in points if top - p[1] <= 0.03)

    def moved(y):
        if y - base <= SKIRT:
            return level + y - base
        if top - y <= LIP:
            return level + tall - (top - y)
        return level + SKIRT + (y - base - SKIRT) / (top - base - SKIRT - LIP) * (tall - SKIRT - LIP)
    meshes, done = [dict(m, data=bytearray(m['data'])) for m in model['meshes']], set()
    for f in mine:
        mesh, face = f[0], f[2]
        attrs = model['meshes'][mesh]['attrs']
        step = struct.calcsize('<' + ''.join(gf2glb.FS[a['fmt']][0] * a['count'] for a in attrs))
        where = struct.calcsize('<' + ''.join(gf2glb.FS[a['fmt']][0] * a['count'] for a in attrs[:next(i for i, a in enumerate(attrs) if a['type'] == 0)]))
        bone = next(g['bone'] for g in model['groups'] if g['mesh'] == mesh)
        origin, unit = placed(bone, (0.0, 0.0, 0.0)), placed(bone, (1.0, 1.0, 1.0))
        for v in face:
            if (mesh, v) in done:
                continue
            done.add((mesh, v))
            at = v * step + where
            x, y, z = struct.unpack_from('<3f', meshes[mesh]['data'], at)
            here = placed(bone, (x, y, z))
            struct.pack_into('<3f', meshes[mesh]['data'], at, x, (moved(here[1]) - origin[1]) / (unit[1] - origin[1]),
                             (here[2] + ahead - origin[2]) / (unit[2] - origin[2]))
    out = only(dict(model, meshes=[dict(m, data=bytes(m['data'])) for m in meshes]), mine)
    out['height'] = tall
    return out


def clipped(model, faces, axes, bounds):
    """only() of `faces`, each cut at `bounds` (tile_clip.clip over the two coordinates `axes` of its corners): nothing of the model lies past
    them; its new vertices are the corners' own, weighed. `height`: the highest point kept."""
    return built(model, [(f, tile_clip.clip([(p[axes[0]], p[axes[1]]) for p in f[6]], bounds)) for f in faces])


def built(model, pieces):
    """only() of the faces of `pieces` [(face, the weights of its cut's corners as tile_clip.clip gives them)], the new corners weighed from the
    face's own. `height`: the highest point kept."""
    meshes, rows, added, kept, high = model['meshes'], {}, {}, [], None
    for f, parts in pieces:
        mesh, poly, face, points = f[0], f[1], f[2], f[6]
        if not parts:
            continue
        if mesh not in rows:
            attrs = meshes[mesh]['attrs']
            form = '<' + ''.join(gf2glb.FS[a['fmt']][0] * a['count'] for a in attrs)
            data = bytes(meshes[mesh]['data'])
            step = struct.calcsize(form)
            rows[mesh] = (form, list(struct.iter_unpack(form, data[:len(data) // step * step])))
            added[mesh] = []
        form, verts = rows[mesh]
        ids = []
        for weights in parts:
            own = next((face[k] for k in range(3) if weights[k] > 1 - 1e-9), None)
            if own is None:
                values = [sum(w * verts[v][i] for w, v in zip(weights, face)) for i in range(len(verts[face[0]]))]
                values = [v if c in 'fe' else int(round(v)) for v, c in zip(values, form[1:])]
                own = len(verts) + len(added[mesh])
                added[mesh].append(struct.pack(form, *values))
            ids.append(own)
        kept += [(mesh, poly, [ids[0], ids[i], ids[i + 1]]) for i in range(1, len(ids) - 1)]
        for weights in parts:
            y = sum(w * p[1] for w, p in zip(weights, points))
            high = y if high is None else max(high, y)
    out = only(model, kept)
    out['meshes'] = [dict(m, data=bytes(m['data']) + b''.join(added[i])) if added.get(i) else m for i, m in enumerate(out['meshes'])]
    out['height'] = high
    return out


# A course of an open-air cliff is a box, and every face in it looks out (added-cliffs-design-2.md): cells and degrees.
TILT, WALL_TILT = 15, 60      # from flat, the least a face of a course and of a wall in water tilts
SKIRT_UNDER, DEPTH = 0.13, 0.1      # how far under its level a course's lowest face may dip; how far in front of its foot line it may bulge


def looks(f, way, tilt):
    """Whether the face `f` (as faced() gives it) looks out `way` ('south' or 'east') more than sideways, tilted `tilt` degrees or more from
    flat: by its own corners, turned as its file's normals say."""
    a, b, c = f[6]
    u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
    n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
    if sum(x * y for x, y in zip(n, f[7])) < 0:
        n = [-x for x in n]
    size = math.hypot(*n)
    if size < 1e-9 or abs(n[1]) > size * math.cos(math.radians(tilt)) + 1e-9:
        return False
    return n[2] > 0 and n[2] >= abs(n[0]) if way == 'south' else n[0] > 0 and n[0] > abs(n[2])


def boxed(points, planes):
    """The triangle `points` cut to the half spaces `planes` [(axis or a plane's normal, value, keep what is over it)]: a list of (the corners'
    weights, the points)."""
    shape = [((1.0, 0.0, 0.0), points[0]), ((0.0, 1.0, 0.0), points[1]), ((0.0, 0.0, 1.0), points[2])]
    for axis, value, over in planes:
        shape = halved(shape, axis, value, over)
        if not shape:
            return []
    return shape


def halved(shape, axis, value, over):
    """The part of the polygon `shape` [(weights, point)] over (or under) `value` on `axis` (or along a plane's normal); [] where nothing is."""
    out = []
    at = (lambda p: p[axis]) if isinstance(axis, int) else (lambda p: sum(a * b for a, b in zip(axis, p)))
    for n, (w, p) in enumerate(shape):
        w2, q = shape[(n + 1) % len(shape)]
        here, there = (at(p) - value) * (1 if over else -1), (at(q) - value) * (1 if over else -1)
        if here >= -1e-9:
            out.append((w, p))
        if (here > 1e-9 and there < -1e-9) or (here < -1e-9 and there > 1e-9):
            s = here / (here - there)
            out.append((tuple(a + (b - a) * s for a, b in zip(w, w2)), tuple(a + (b - a) * s for a, b in zip(p, q))))
    return out if len(out) >= 3 else []


def hollowed(model, placed, boxes, grow=0.02):
    """`model` less what of it stands in a box of `boxes` [(x0, x1, y0, y1, z0, z1)], in the cells `placed` gives: the faces that reach no box
    kept as they are, the others replaced by their parts outside it. The box is grown `grow` past its sides, ceiling and back, not past its
    front, and starts a hair over its floor, which stays. The model itself where nothing reaches."""
    pieces, cut = [], False
    for f in faced(model, placed, ''):
        kept = [list(zip(((1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)), f[6]))]
        for x0, x1, y0, y1, z0, z1 in boxes:
            low, high = (x0 - grow, y0 + 0.01, z0 - grow), (x1 + grow, y1 + grow, z1)
            after = []
            for shape in kept:
                within = shape
                for i in range(3):
                    within = halved(halved(within, i, low[i], True), i, high[i], False) if within else []
                if not within or not fanned(within) or any(max(p[i] for _, p in within) - low[i] < 1e-6 or high[i] - min(p[i] for _, p in within) < 1e-6 for i in range(3)):
                    after.append(shape)      # nothing of it in the box
                    continue
                cut, rest = True, shape
                for axis, value, over in ((0, low[0], False), (0, high[0], True), (2, low[2], False), (2, high[2], True), (1, high[1], True), (1, low[1], False)):
                    after += [list(t) for t in fanned(halved(rest, axis, value, over) or [])]
                    rest = halved(rest, axis, value, not over)
                    if not rest:
                        break
            kept = after
        pieces += [(f, [w for w, _ in shape]) for shape in kept]
    return built(model, pieces) if cut else model


boxed_to = boxed      # straights() names its own switch `boxed`


def fanned(shape):
    """The triangles of the convex cut `shape` (as boxed() gives it) that have any area."""
    out = []
    for n in range(1, len(shape) - 1):
        tri = (shape[0], shape[n], shape[n + 1])
        a, b, c = (p for _, p in tri)
        u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        if math.hypot(u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]) > 1e-7:
            out.append(tri)
    return out


def level_of(faces):
    """The half-cell level a course of the outward faces `faces` stands on: at or just above their lowest point, which may dip SKIRT_UNDER
    under it. None where it is farther from a level: that band is no course."""
    if not faces:
        return None
    low = min(f[4] for f in faces)
    level = math.ceil(low * 2 - 0.04) / 2
    return level if level - low <= SKIRT_UNDER + 1e-6 else None


def complete(shapes, along, first, length, level, top):
    """Whether the triangles `shapes` hold, in every half cell of `length` from `first` along the axis `along`, a face at the foot and one
    reaching the top, and fill the length."""
    spans = [(min(p[along] for _, p in s), max(p[along] for _, p in s), min(p[1] for _, p in s), max(p[1] for _, p in s)) for s in shapes]
    if not spans or min(s[0] for s in spans) > first + 0.02 or max(s[1] for s in spans) < first + length - 0.02:
        return False
    for half in range(int(round(length * 2))):
        here = [s for s in spans if s[0] < first + half / 2 + 0.49 and s[1] > first + half / 2 + 0.01]
        if not here or min(s[2] for s in here) > level + 0.02 or max(s[3] for s in here) < top - 0.02:
            return False
    return True


# How far behind its cell's line a leaning side's course stands (made_ground.LEAN - make_zone.PROUD): an inside corner's mitre goes no further.
STOOD_BACK = 0.35


def box_cut(model, faces, line, x0, length, z_at, high, upright, ends=(False, False)):
    """(the cut, (middle x, its level, the z of its crest line, or of a standing wall's own)) of the course of `length` cells from x0 among the
    band `faces`, `high` cells: only what looks out, cut on all sides; None where it is not a whole course."""
    tilt = WALL_TILT if upright else TILT
    mine = [f for f in faces if abs(f[3][2] - z_at) <= REACH + 0.5 and looks(f, 'south', tilt)
            and max(p[0] for p in f[6]) > x0 + 1e-6 and min(p[0] for p in f[6]) < x0 + length - 1e-6]
    mine = [f for f in mine if min(p[2] for p in f[6]) < z_at + REACH and max(p[2] for p in f[6]) > z_at - REACH]
    level = level_of([f for f in mine if abs(f[3][2] - z_at) <= REACH])
    if level is None:
        return None
    top = level + high
    run = [(0, x0, True), (0, x0 + length, False), (1, level - SKIRT_UNDER, True), (1, top, False)]
    points = [p for f in mine for s in fanned(boxed(f[6], run)) for _, p in s]
    ahead = [p[2] for p in points if p[1] <= level + 0.02]
    crest = [p[2] for p in points if p[1] >= top - 0.05]
    if not ahead or not crest:
        return None
    if upright:
        stands = sum(p[2] for p in points) / len(points)
        depth = [(2, stands - DEPTH, True), (2, stands + DEPTH, False)]
    else:
        stands = sum(crest) / len(crest)
        depth = [(2, stands, True), (2, max(ahead) + DEPTH, False)]
    pieces = [(f, boxed(f[6], run + depth)) for f in mine]
    if not complete([tri for _, s in pieces for tri in fanned(s)], 0, x0, length, level, top):
        return None
    if any(ends) and not upright:      # at an inside corner the two courses meet in a mitre: a lean longer there, cut on the diagonal
        lean = min(max(ahead) - stands, STOOD_BACK)
        foot = stands + lean
        west, east = x0 - (lean if ends[0] else 0), x0 + length + (lean if ends[1] else 0)
        wide = [(0, west, True), (0, east, False)] + run[2:] + depth
        if ends[0]:
            wide.append(((1.0, 0.0, -1.0), x0 - foot, True))
        if ends[1]:
            wide.append(((1.0, 0.0, 1.0), x0 + length + foot, False))
        mine = [f for f in faces if abs(f[3][2] - z_at) <= REACH + 0.5 and looks(f, 'south', tilt)
                and max(p[0] for p in f[6]) > west + 1e-6 and min(p[0] for p in f[6]) < east - 1e-6
                and min(p[2] for p in f[6]) < z_at + REACH and max(p[2] for p in f[6]) > z_at - REACH]
        pieces = [(f, boxed(f[6], wide)) for f in mine]
        kept_ = [tri for _, s in pieces for tri in fanned(s)]
        crests = [p[0] for s in kept_ for _, p in s if p[1] >= top - 0.05]
        if not crests or (ends[0] and min(crests) > west + 0.02) or (ends[1] and max(crests) < east - 0.02):
            return None      # the source does not go on that far
    cut = built(model, [(f, [w for w, _ in s]) for f, s in pieces if fanned(s)])
    cut['height'] = round(cut['height'] - level, 3)
    return cut, (x0 + length / 2, level, round(stands, 3))


def straights(model, placed, prefix, length, count, tall=1.2, foot=None, high=None, upright=False, ends=(False, False), boxed=False):
    """Up to `count` straight south-facing lengths of `length` cells of the materials whose names begin `prefix`, from different places, the
    fullest first: [(the model with only that length, cut at its ends, its `height` above its lowest y; (middle x, lowest y, line z) in cells)].
    A cliff is taken over its whole height; a room's wall (`foot` given) over `tall`. Fullest: a face in the most of its half cells,
    then the most faces; a length with fewer than half of its half cells holding anything is no run. `prefix`: a name's beginning or a tuple of
    them. `foot`: the highest level a length may start at (a room's wall stands on its floor, its top trim is not a length of its own).
    `boxed`: a cave's rock, each length a box (walled)."""
    faces = faced(model, placed, prefix)
    lines = {}      # (line z, level): the half cells along x with a face, and their z
    for _, _, _, (x, _, z), low, way, points, _ in faces:
        if way == 'south':
            first, past = math.floor(min(p[0] for p in points) * 2 + 1e-6), math.ceil(max(p[0] for p in points) * 2 - 1e-6)
            halves = lines.setdefault((round(z), math.floor(low + 0.25)), {})
            for half in range(first, max(past, first + 1)):
                halves.setdefault(half, []).append(z)
    found = []
    for (line, level), halves in sorted(lines.items()):
        if foot is not None and level > foot:
            continue
        for x0 in sorted({h // 2 for h in halves}):
            held = [z for h in range(2 * x0, 2 * (x0 + length)) for z in halves.get(h, ())]
            score = (sum(h in halves for h in range(2 * x0, 2 * (x0 + length))), len(held))
            if held and score[0] >= length:
                found.append((score, line, level, x0, sum(held) / len(held)))
    found.sort(key=lambda c: (-c[0][0], -c[0][1], c[1], c[2], c[3]))
    out, taken = [], []
    for _, line, level, x0, z_at in found:
        if len(out) == count or any(l == line and v == level and abs(x0 - x) < length for l, v, x in taken):
            continue
        if high is not None:      # one course: a box of its own, or nothing here
            near = [f for f in faces if max(p[0] for p in f[6]) > x0 - ends[0] + 1e-6 and min(p[0] for p in f[6]) < x0 + length + ends[1] - 1e-6 and level - 0.25 <= f[3][1]]
            found_ = box_cut(model, near, line, x0, length, z_at, high, upright, ends)
            if found_:
                taken.append((line, level, x0))
                out.append(found_)
            continue
        if boxed:
            found_ = walled(model, faces, x0, length, level, z_at, ends)
            if found_:
                taken.append((line, level, x0))
                out.append(found_)
            continue
        taken.append((line, level, x0))
        top = level + tall if foot is not None else math.inf
        mine = [f for f in faces if max(p[0] for p in f[6]) > x0 + 1e-6 and min(p[0] for p in f[6]) < x0 + length - 1e-6
                and level - 0.25 <= f[3][1] < top and abs(f[3][2] - z_at) <= REACH]
        if foot is None:      # a cliff leans: it is stood by the line of its top, so all of it lies in front of the face it dresses
            corners = [p for f in mine if f[5] == 'south' for p in f[6]]
            top_ = max(p[1] for p in corners)
            crest = [p[2] for p in corners if p[1] >= top_ - 0.05]
            z_at = sum(crest) / len(crest)
        if foot is None and any(ends):      # a leaning course at an inside corner: a lean longer there, cut on the diagonal (box_cut's mitre)
            lean = max(p[2] for p in corners) - z_at
            back = min(lean, STOOD_BACK)      # the other course's crest stands that far behind the corner: past it this one is a blade
            west, east = x0 - (back if ends[0] else 0), x0 + length + (back if ends[1] else 0)
            wide = [(0, west, True), (0, east, False)]
            if ends[0]:
                wide.append(((1.0, 0.0, -1.0), x0 - z_at - back, True))
            if ends[1]:
                wide.append(((1.0, 0.0, 1.0), x0 + length + z_at + back, False))
            mine = [f for f in faces if max(p[0] for p in f[6]) > west + 1e-6 and min(p[0] for p in f[6]) < east - 1e-6
                    and level - 0.25 <= f[3][1] and abs(f[3][2] - z_at) <= REACH]
            pieces = [(f, boxed_to(f[6], wide)) for f in mine]
            crests = [p[0] for _, s in pieces for tri in fanned(s) for _, p in tri if p[1] >= top_ - 0.05]
            if not crests or (ends[0] and min(crests) > west + 0.05) or (ends[1] and max(crests) < east - 0.05):
                continue      # the source does not go on that far
            cut = built(model, [(f, [w for w, _ in s]) for f, s in pieces if fanned(s)])
        else:
            cut = clipped(model, mine, (0, 1), ((0, x0, True), (0, x0 + length, False)) + (((1, top, False),) if foot is not None else ()))
        cut['height'] = round(cut['height'] - level, 3)
        out.append((cut, (x0 + length / 2, level, round(z_at, 3))))
    return out


def walled(model, faces, x0, length, level, z_at, ends):
    """(the cut, (middle x, its level, the z of its crest line)) of a cave's wall of `length` cells from x0, as a box: the faces that look out
    and a flat ledge between them, cut from the crest's line to DEPTH in front of the foot's line, between its two ends (at an inside corner a
    lean longer, on the diagonal). None where nothing looks out, or the source does not go on into the corner."""
    def near(west, east):
        return [f for f in faces if max(p[0] for p in f[6]) > west + 1e-6 and min(p[0] for p in f[6]) < east - 1e-6
                and level - 0.25 <= f[3][1] and abs(f[3][2] - z_at) <= REACH]

    def flat(f):
        return f[7][1] > 0 and f[7][1] >= math.hypot(*f[7]) * math.cos(math.radians(TILT))

    run = [(0, x0, True), (0, x0 + length, False), (1, level - SKIRT_UNDER, True)]
    points = [p for f in near(x0, x0 + length) if looks(f, 'south', TILT) for s in fanned(boxed_to(f[6], run)) for _, p in s]
    if not points:
        return None
    top, low = max(p[1] for p in points), min(p[1] for p in points)
    crest = [p[2] for p in points if p[1] >= top - 0.05]
    crest, foot = sum(crest) / len(crest), max(p[2] for p in points if p[1] <= low + 0.02)
    lean = foot - crest
    west, east = x0 - (lean if ends[0] else 0), x0 + length + (lean if ends[1] else 0)
    sides = [(0, west, True), (0, east, False)] + run[2:] + [(1, top, False), (2, crest, True)]
    if ends[0]:
        sides.append(((1.0, 0.0, -1.0), x0 - foot, True))
    if ends[1]:
        sides.append(((1.0, 0.0, 1.0), x0 + length + foot, False))
    pieces = []
    for f in near(west, east):
        if looks(f, 'south', TILT):
            pieces.append((f, boxed_to(f[6], sides + [(2, foot + DEPTH, False)])))
        elif flat(f):
            pieces.append((f, boxed_to(f[6], sides + [(2, foot, False)])))
    pieces = [(f, s) for f, s in pieces if fanned(s)]
    shapes = [tri for _, s in pieces for tri in fanned(s)]
    if not complete(shapes, 0, x0, length, max(level, low), top):      # a tongue with gaps: the next place
        return None
    crests = [p[0] for tri in shapes for _, p in tri if p[1] >= top - 0.05]
    if not crests or (ends[0] and min(crests) > west + 0.05) or (ends[1] and max(crests) < east - 0.05):
        return None
    cut = built(model, [(f, [w for w, _ in s]) for f, s in pieces])
    cut['height'] = round(cut['height'] - level, 3)
    return cut, (x0 + length / 2, level, round(crest, 3))


def course(model, placed, name, length, count, high, ends=(False, False)):
    """straights() of one course of the cliff `name` and its `edge_` layer: a box from its level to `high` above it (box_cut), stood by the
    line of its top."""
    return straights(model, placed, (name, 'edge_' + name), length, count, high=high, ends=ends)


def upright(model, placed, name, length, count, high):
    """As course(), for a wall that stands upright (the foot of a cliff in water): stood by the line of its own faces."""
    return straights(model, placed, (name, 'edge_' + name), length, count, high=high, upright=True)


def profile(model, placed, name, high, heights, standing=False, worn_by_row=False):
    """The rows of one course `high` cells of the cliff `name`, read from one complete cut of it, at the row `heights` (cells over its foot):
    dict(high, rate (its pictures' run a cell), rows: [dict(up, back (cells behind the foot), up_value (the second set's height), fringe
    ((the third set's run a cell, its height) or None on the bare rock), colour)]). None where the source has no whole cut. `worn_by_row`:
    each row also says the material the donor wears up to it (`material`), for a course that changes its material up its height."""
    cut_of = upright if standing else course
    found = next((f for n in (2, 1, 4) for f in [cut_of(model, placed, name, n, 3, high)] if f), None)
    if not found:
        return None
    cut, (mx, level, _) = found[0]
    points = {}      # (mesh, vertex) -> (x, height over the foot, z, second set, third set, colour)
    read = {}
    spans = []      # (the height of a face's middle over the foot, its material)
    for f in faced(cut, placed, name):
        if min(p[1] for p in f[6]) - level < -0.02:      # a skirt under the foot: not a row of the course
            continue
        mesh = cut['meshes'][f[0]]
        spans.append((f[3][1] - level, mesh['polys'][f[1]]['material']))
        if f[0] not in read:
            form = '<' + ''.join(gf2glb.FS[a['fmt']][0] * a['count'] for a in mesh['attrs'])
            read[f[0]] = list(struct.iter_unpack(form, bytes(mesh['data'])))
        for vertex, p in zip(f[2], f[6]):
            values, at = {}, 0
            for a in mesh['attrs']:
                values[a['type']] = read[f[0]][vertex][at:at + a['count']]
                at += a['count']
            points[f[0], vertex] = (p[0] - mx, p[1] - level, p[2], values.get(4, (0.0, 0.0)), values.get(5, (-0.05, 0.0)),
                                    values.get(7, (255, 255, 255, 255)))
    def slope(pairs):
        if len({a for a, _ in pairs}) < 2:
            return 0.0
        ax, ay = (sum(v[i] for v in pairs) / len(pairs) for i in (0, 1))
        return sum((a - ax) * (b - ay) for a, b in pairs) / sum((a - ax) ** 2 for a, _ in pairs)
    rows = []
    for h in heights:
        near = min(abs(v[1] - h) for v in points.values())
        mine = [v for v in points.values() if abs(v[1] - h) <= near + 0.045]
        mean = lambda of: sum(map(of, mine)) / len(mine)
        worn = [v for v in mine if v[4][0] > -0.04]
        fringe = (round(abs(slope([(v[0], v[4][0]) for v in worn])), 3), round(sum(v[4][1] for v in worn) / len(worn), 3)) if worn else None      # a row between a fringed band and a bare one holds both
        rows.append(dict(up=round(h / high, 4) if h < high else 1.0, z=mean(lambda v: v[2]), up_value=round(mean(lambda v: v[3][1]), 3), fringe=fringe,
                         colour=tuple(int(round(mean(lambda v, i=i: v[5][i]))) for i in range(4))))
    rows[-1]['up'] = 1.0      # the last row is the crest, on the land
    for n, row in enumerate(rows if worn_by_row else ()):      # the band under a row (the foot's row: the band over it)
        low, top = heights[max(n - 1, 0)], heights[max(n, 1)]
        within = [material for h, material in spans if low <= h < top] or [min(spans, key=lambda s: abs(s[0] - (low + top) / 2))[1]]
        row['material'] = max(sorted(set(within)), key=within.count)
    foot = rows[0]['z']
    for row in rows:
        row['back'] = round(foot - row.pop('z'), 3)
    return dict(high=high, rate=round(abs(slope([(v[0], v[3][0]) for v in points.values()])), 3), rows=rows)


def straight(model, placed, prefix, length, tall=1.2):
    """The fullest of straights(), or None."""
    found = straights(model, placed, prefix, length, 1, tall)
    return found[0] if found else None


def even(model, placed, prefix, length):
    """The fullest of straights() whose two ends have the same section (top, its crest's and its foot's z) and whose middle rises over neither:
    laid cell beside cell it reads as one ledge (BUG-5e1a7c73). Where no length has such ends, straight()."""
    for cut, (middle, low, line) in straights(model, placed, prefix, length, 200):
        points = [p for f in faced(cut, placed, prefix) for p in f[6]]
        ends = []
        for x in (middle - length / 2, middle + length / 2):
            here = [p for p in points if abs(p[0] - x) < 0.02]
            if here:
                top = max(p[1] for p in here)
                ends.append((top, max(p[2] for p in here if p[1] >= top - 0.05), max(p[2] for p in here)))
        if (len(ends) == 2 and all(abs(a - b) <= 0.02 for a, b in zip(*ends)) and max(p[1] for p in points) <= ends[0][0] + 0.05
                and max(p[2] for p in points) <= ends[0][2] + 0.1):
            return cut, (middle, low, line)
    return straight(model, placed, prefix, length)


def clump(model, placed, prefix):
    """(the model with only one whole clump of the materials whose names begin `prefix`, the middle (x, lowest y, z) it is stood by): the run
    of faces sharing corners with the most of them, and every run whose middle lies inside its box (leaf cards); None with no such face."""
    faces = faced(model, placed, prefix)
    at = {}
    for n, f in enumerate(faces):
        for p in f[6]:
            at.setdefault(tuple(round(c, 2) for c in p), []).append(n)
    runs, seen = [], set()
    for start in range(len(faces)):
        if start in seen:
            continue
        seen.add(start)
        run, todo = [], [start]
        while todo:
            run.append(todo.pop())
            for p in faces[run[-1]][6]:
                for n in at[tuple(round(c, 2) for c in p)]:
                    if n not in seen:
                        seen.add(n)
                        todo.append(n)
        runs.append(run)
    if not runs:
        return None
    box = lambda run: [(min(p[i] for n in run for p in faces[n][6]), max(p[i] for n in run for p in faces[n][6])) for i in range(3)]
    core = box(max(runs, key=len))
    mine = [n for run in runs if all(core[i][0] <= sum(box(run)[i]) / 2 <= core[i][1] for i in (0, 2)) for n in run]
    (x0, x1), (low, high), (z0, z1) = box(mine)
    cut = only(model, [(faces[n][0], faces[n][1], faces[n][2]) for n in sorted(mine)])
    cut['height'] = round(high - low, 3)
    return cut, ((x0 + x1) / 2, low, (z0 + z1) / 2)


def corner(model, placed, prefix, tall=1.2, boxed=False, over=None):
    """(the model with only one outer corner kept, the middle (x, lowest y, z) of its cell): where a south face near a cell's south edge and an
    east face near its east edge stand in one cell, with neither going on past it; the one with the most faces. None where the source has none. `boxed`: a cave's rock, only what looks out south or
    east, to DEPTH past its own foot, so that its height is its own and no wall across the passage comes with it."""
    faces = faced(model, placed, prefix)
    south, east = {}, {}
    for f in faces:
        (x, _, z), low, way = f[3], f[4], f[5]
        level = math.floor(low + 0.25)
        if way == 'south':
            south.setdefault((math.floor(x), math.floor(z - 0.25), level), []).append(f)
        elif way == 'east':
            east.setdefault((math.floor(x - 0.25), math.floor(z), level), []).append(f)
    best = None
    for key in sorted(set(south) & set(east)):
        cx, cz, level = key
        if over is not None and max(p[1] for f in south[key] + east[key] for p in f[6]) <= over:      # wholly under the water
            continue
        if (cx + 1, cz, level) in south or (cx, cz + 1, level) in east:
            continue
        if best is None or len(south[key]) + len(east[key]) > len(south[best]) + len(east[best]):
            best = key
    if best is None:
        return None
    cx, cz, level = best
    mine = [f for f in faces if cx <= f[3][0] < cx + 1.5 and cz <= f[3][2] < cz + 1.5 and level - 0.25 <= f[3][1] < level + tall]
    far = [cx + 1.5, cz + 1.5]
    if boxed:
        mine = [f for f in mine if looks(f, 'south', TILT) or looks(f, 'east', TILT)]
        for axis, own, n in ((2, south[best], 1), (0, east[best], 0)):
            points = [p for f in own for p in f[6]]
            low = min(p[1] for p in points)
            far[n] = min(far[n], max(p[axis] for p in points if p[1] <= low + 0.02) + DEPTH)
        if not mine:
            return None
    return clipped(model, mine, (0, 2), ((0, cx, True), (0, far[0], False), (1, cz, True), (1, far[1], False))), (cx + 0.5, level if over is None else over, cz + 0.5)      # a rock in water keeps the donor's water height


CORNERS = ((((0, 1), (1, 0)), 0), (((1, 0), (0, -1)), 90), (((0, -1), (-1, 0)), 180), (((-1, 0), (0, 1)), 270))


def shaped(cells, open_, lengths, corner):
    """[(middle, turn, scale, which)] for the cells `cells` by the shape of their run: with `corner`, a cell open on two sides that meet takes
    the corner piece at its middle (which: 'corner'); every other open side is run along as along() does, each run covered by the longest of
    `lengths` that fit, none squeezed (which: the length)."""
    cells = set(cells)
    out, done = [], set()
    if corner:
        for c in sorted(cells, key=lambda c: (c[1], c[0])):
            for sides, turn in CORNERS:
                if all((c[0] + dx, c[1] + dz) in open_ for dx, dz in sides):
                    out.append(((c[0] + 0.5, c[1] + 0.5), turn, 1.0, 'corner'))
                    done |= {(c, side) for side in sides}
                    break
    for (dx, dz), turn in SIDES:
        lit = [(x, z) for x, z in cells if (x + dx, z + dz) in open_ and ((x, z), (dx, dz)) not in done]
        for line, start, n in runs([(z, x) for x, z in lit] if dz else lit):
            edge = line + (1 if dx + dz > 0 else 0)
            while n:
                each = max((v for v in lengths if v <= n), default=min(lengths))
                mid = start + min(each, n) / 2
                out.append(((mid, edge) if dz else (edge, mid), turn, round(min(each, n) / each, 4), each))
                start, n = start + min(each, n), n - min(each, n)
    return out


# (a run's turn, its first or last end) -> (the turn of a side that goes on from that end toward the low ground, whether it starts there or ends there)
INSIDE = {(0, 0): (90, 'start'), (0, 1): (270, 'start'), (180, 0): (90, 'end'), (180, 1): (270, 'end'),
          (90, 0): (0, 'start'), (90, 1): (180, 'start'), (270, 0): (0, 'end'), (270, 1): (180, 'end')}


def inside(sides, turn, line, at, end, foot, high):
    """Whether the run of turn `turn` on `line` meets an inside corner at its end `at` (`end` 0 its first, 1 its last). A side stood back from
    its cell's line says that line as `edge`."""
    other, part = INSIDE[turn, end]
    return any(s['turn'] == other and s['foot'] == foot and s['high'] == high and abs(s.get('edge', s['line']) - at) < 1e-6
               and abs((s['start'] if part == 'start' else s['start'] + s['length']) - line) < 1e-6 for s in sides)


def on_sides(sides, lengths, corner, mitre=False, around=None, whole=False):
    """[(middle, turn, scale, which, foot, high, wet, (its first end, its last: whether an inside corner is there))]; with `mitre`, the piece at such an end is at most a cell long (the inside
    cuts are); `around`: the sides an inside corner is told from, where they are more than `sides`. of the pieces standing on the upright sides `sides` (made_ground.sides): sides that touch
    and share turn, foot and height are one run, covered by the longest of `lengths(foot, high, wet)` that fit; with `corner`, a cell whose two
    whole sides meet at one foot and height takes the corner piece (which: 'corner'): a function `corner(foot, high, wet)` says whether it fits
    there, else the two sides run on. `whole`: no piece is squeezed, a run under three quarters of the shortest that fits takes none."""
    held = {}      # (cell, turn, foot, high, wet) -> [sides]
    for s in sides:
        held.setdefault((s['cell'], s['turn'], s['foot'], s['high'], s['low_role'] == 'bed'), []).append(s)
    out, done = [], set()
    if corner:
        turns = {((0, 1), (1, 0)): (0, 90), ((1, 0), (0, -1)): (90, 180), ((0, -1), (-1, 0)): (180, 270), ((-1, 0), (0, 1)): (270, 0)}
        for (cell, turn, foot, high, wet), mine in sorted(held.items()):
            for pair, stood in CORNERS:
                first, second = turns[pair]
                other = (cell, second, foot, high, wet)
                if turn != first or len(mine) != 2 or len(held.get(other, ())) != 2:
                    continue
                if (cell, turn, foot, high, wet) in done or other in done:
                    continue
                if callable(corner) and not corner(foot, high, wet):
                    continue
                out.append(((cell[0] + 0.5, cell[1] + 0.5), stood, 1.0, 'corner', foot, high, wet, (False, False)))
                done |= {(cell, turn, foot, high, wet), other}
    lines = {}
    for key, mine in held.items():
        if key not in done:
            lines.setdefault((key[1], mine[0]['line'], key[2], key[3], key[4], mine[0].get('edge', mine[0]['line'])), []).extend((s['start'], s['length']) for s in mine)
    for (turn, line, foot, high, wet, edge), parts in sorted(lines.items()):
        runs_ = []
        for start, length in sorted(parts):
            if runs_ and abs(runs_[-1][0] + runs_[-1][1] - start) < 1e-6:
                runs_[-1][1] += length
            else:
                runs_.append([start, length])
        fitting = lengths(foot, high, wet)
        for start, n in runs_ if fitting else ():
            first, last = start, start + n
            among = sides if around is None else around
            mitred = inside(among, turn, edge, first, 0, foot, high), inside(among, turn, edge, last, 1, foot, high)
            while n > 1e-6:
                cap = n
                if mitre and mitred[0] and abs(start - first) < 1e-6:
                    cap = min(n, 1)
                elif mitre and mitred[1]:      # the last cell is kept for the mitred piece
                    cap = n - 1 if n > 1 + 1e-6 else n
                each = max((v for v in fitting if v <= cap + 1e-6), default=min(fitting))
                take = min(each, n)
                if whole and take < 0.75 * each - 1e-6:
                    start, n = start + take, n - take
                    continue
                mid = start + take / 2
                ends = mitred[0] and abs(start - first) < 1e-6, mitred[1] and abs(start + take - last) < 1e-6
                out.append(((mid, line) if turn in (0, 180) else (line, mid), turn, round(take / each, 4), each, foot, high, wet, ends))
                start, n = start + take, n - take
    return out


def runs(cells):
    """`cells` -> [(first cell, how many)] along x of the cells of one row that touch, and along z the same, by the side asked (see `along`)."""
    out = []
    for c in sorted(cells):
        if out and out[-1][0] == c[0] and out[-1][1] + out[-1][2] == c[1]:
            out[-1][2] += 1
        else:
            out.append([c[0], c[1], 1])
    return out


SIDES = (((0, 1), 0), ((1, 0), 90), ((0, -1), 180), ((-1, 0), 270))      # the open side, and the turn that faces it


def along(cells, open_, length):
    """[(middle (x, z) on the open edge, turn, scale along the run)] of the pieces standing along the cells `cells` wherever a side of one is in
    `open_`: each run of touching cells cut into as few lengths of at most `length` as cover it."""
    out = []
    for (dx, dz), turn in SIDES:
        lit = [(x, z) for x, z in cells if (x + dx, z + dz) in open_]
        keyed = [(z, x) for x, z in lit] if dz else lit
        for line, start, n in runs(keyed):
            count = -(-n // length)
            each = n / count
            for i in range(count):
                mid = start + each * (i + 0.5)
                edge = line + (1 if dx + dz > 0 else 0)
                out.append(((mid, edge) if dz else (edge, mid), turn, round(each / length, 4)))
    return out


def through(cells, length):
    """[(middle (x, z), turn, scale along the run)] of the pieces standing through the middle of `cells`: the cells that touch along x as runs that
    way, the rest as runs along z (a cell alone lies along x), each cut into as few lengths of at most `length` as cover it."""
    cells = set(cells)
    flat = {(x, z) for x, z in cells if (x - 1, z) in cells or (x + 1, z) in cells}
    lone = {(x, z) for x, z in cells - flat if (x, z - 1) not in cells and (x, z + 1) not in cells}
    out = []
    for turn, keyed in ((0, [(z, x) for x, z in flat | lone]), (90, list(cells - flat - lone))):
        for line, start, n in runs(keyed):
            count = -(-n // length)
            each = n / count
            for i in range(count):
                mid = start + each * (i + 0.5)
                out.append(((mid, line + 0.5) if not turn else (line + 0.5, mid), turn, round(each / length, 4)))
    return out
