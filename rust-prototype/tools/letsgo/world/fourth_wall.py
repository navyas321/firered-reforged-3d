"""The side a room of Let's Go's lacks (BUG-5e1a7c5d, design fourth-wall A): its own side wall's plain stretch, turned to look north and laid cell
by cell south of the floor, the side walls carried on to it, a dark doorway at each way out to the south, and black above and behind. It is added
to the written models/<zone>.glb under materials ending `_fourthwall`, by which the game knows it and takes it away when the eye is behind it."""
import json
import math
import struct

import made_rooms

MARK = '_fourthwall'
BLACK = 'combg'      # the room's own black (bm_combg01_01)
THIN = 1.2      # cells: a side wall's end is no thicker
TALL = 1.5      # cells: and at least so high (a low ledge is no wall)
ABOVE = 0.6      # cells: how far the rail and cap stand over a wall row's top
EPS = 0.02
PROUD = 0.3      # cells
BACK = 0.15      # cells: how far back along a side wall its carried length also lies, just behind the wall's own faces
UNDER = 0.004
NEAR = 0.0015      # two faces nearer than this fight for the same pixels      # cells: how far the added wall's level faces lie under the room's own where both cover a spot


# how high the way out stands open, cells: over RED's cap (1.47) as the camera sees him from half a cell behind the wall, at play's 0.42 rad and
# the steeper rooms (BUG-5e1a7c5d: the lintel cut his cap); a lower wall keeps a lintel a tenth under its own top
DOOR = 2.2


def read(data):
    """(the glb's JSON, its bytes) as they stand."""
    size = struct.unpack_from('<I', data, 12)[0]
    return json.loads(data[20:20 + size]), bytearray(data[28 + size:])


def write(j, binary):
    binary = bytes(binary) + b'\0' * (-len(binary) % 4)
    j['buffers'] = [dict(byteLength=len(binary))]
    text = json.dumps(j, separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    total = 12 + 8 + len(text) + 8 + len(binary)
    return b''.join((struct.pack('<4sII', b'glTF', 2, total), struct.pack('<I4s', len(text), b'JSON'), text, struct.pack('<I4s', len(binary), b'BIN\0'), binary))


def values(j, binary, index):
    a = j['accessors'][index]
    view = j['bufferViews'][a['bufferView']]
    kind, width = {5121: ('B', 1), 5123: ('H', 2), 5125: ('I', 4), 5126: ('f', 4)}[a['componentType']]
    n = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[a['type']]
    start, step = view.get('byteOffset', 0) + a.get('byteOffset', 0), view.get('byteStride') or n * width
    return [struct.unpack_from('<%d%s' % (n, kind), binary, start + k * step) for k in range(a['count'])]


def triangles(j, binary):
    """[(material number, [vertex, vertex, vertex])] of the standing meshes; a vertex is {attribute: tuple}, its POSITION in the zone's cells."""
    out = []
    for node in j.get('nodes', []):
        if 'mesh' not in node:
            continue
        off = node.get('translation', (0, 0, 0))
        for prim in j['meshes'][node['mesh']]['primitives']:
            read_ = {name: values(j, binary, i) for name, i in prim['attributes'].items()}
            read_['POSITION'] = [tuple(p[i] + off[i] for i in range(3)) for p in read_['POSITION']]
            index = [v[0] for v in values(j, binary, prim['indices'])]
            for k in range(0, len(index) - 2, 3):
                out.append((prim.get('material'), [{name: rows[i] for name, rows in read_.items()} for i in index[k:k + 3]]))
    return out


def clipped(corners, axis, at, keep):
    """The polygon `corners` less what lies on the far side of `at` along `axis`; `keep` +1 keeps the greater side."""
    out = []
    for i, a in enumerate(corners):
        b = corners[(i + 1) % len(corners)]
        da, db = keep * (a['POSITION'][axis] - at), keep * (b['POSITION'][axis] - at)
        if da >= -1e-6:
            out.append(a)
        if (da > 1e-6 and db < -1e-6) or (da < -1e-6 and db > 1e-6):
            t = da / (da - db)
            out.append({name: tuple(x + (y - x) * t for x, y in zip(a[name], b[name])) for name in a})
    return out


def fan(corners):
    """The triangles of a convex polygon, those with no area left out."""
    out = []
    for i in range(1, len(corners) - 1):
        a, b, c = corners[0], corners[i], corners[i + 1]
        u, v = ([q['POSITION'][k] - a['POSITION'][k] for k in range(3)] for q in (b, c))
        cross = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        if math.hypot(*cross) > 1e-7:
            out.append([a, b, c])
    return out


def side_wall(zone, west):
    """The wall row of the side wall's south end (zones' `wall_faces`), the southmost on the west (or east) half; None where the file has none.
    It says only how far out the wall goes."""
    half = zone['width'] / 2
    ends = [r for r in zone.get('wall_faces', ()) if r['to'] - r['from'] <= THIN and r['top'] >= TALL and ((r['from'] + r['to']) / 2 < half) == west]
    return max(ends, key=lambda r: r['z']) if ends else None


# A side of a room in its own frame: u along the wall, y up, d out of the room from the wall's face at `at`. `w` and `n` are turns about the
# upright; `e` is a mirror, so its triangles are wound the other way round.
FRAME = dict(w=lambda x, y, z, at: (z, y, at - x), e=lambda x, y, z, at: (z, y, x - at), n=lambda x, y, z, at: (-x, y, at - z))
FACE = dict(w=lambda x, y, z: (z, y, -x), e=lambda x, y, z: (z, y, x), n=lambda x, y, z: (-x, y, -z))
INTO = dict(w=(0, 1), e=(0, -1), n=(2, 1))      # the axis and sign of the normal of a face that looks into the room from that side


def framed(tri, side, at):
    out = [dict(c, POSITION=FRAME[side](*c['POSITION'], at), NORMAL=FACE[side](*c['NORMAL'])) for c in tri]
    return out[::-1] if side == 'e' else out


def usable(names, material, tri):
    return material is not None and BLACK not in names[material] and max(c['POSITION'][1] for c in tri) > 0.05


def area(tri):
    a, b, c = (q['POSITION'] for q in tri)
    u, v = [b[k] - a[k] for k in range(3)], [c[k] - a[k] for k in range(3)]
    return math.hypot(u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]) / 2


def plane(tris, names, side, edge):
    """The wall of a side by its shape: of the planes within reach of the walked floor's `edge` that hold tall faces looking into the room, the
    one with the most of them; {at, top, lo, hi} (lo..hi: its run along the wall), None where there is none."""
    axis, sign = INTO[side]
    near, far = (edge - 3.5, edge + 0.5) if side in 'wn' else (edge - 0.5, edge + 3.5)
    found = {}
    for material, t in tris:
        if not usable(names, material, t) or not all(sign * c['NORMAL'][axis] > 0.9 for c in t) or max(c['POSITION'][1] for c in t) < TALL:
            continue
        at = t[0]['POSITION'][axis]
        if not near <= at <= far or max(abs(c['POSITION'][axis] - at) for c in t) > 0.05:
            continue
        along = [c['POSITION'][2 - axis] for c in t]
        one = found.setdefault(round(at, 1), dict(area=0.0, at=at, top=0.0, lo=along[0], hi=along[0]))
        one['area'] += area(t)
        one['top'] = max(one['top'], max(c['POSITION'][1] for c in t))
        one['lo'], one['hi'] = min(one['lo'], min(along)), max(one['hi'], max(along))
    return max(found.values(), key=lambda p: p['area']) if found else None


def depth(tris, names, side, wall):
    """How far past its face a side wall's own top reaches, out of the room, at its south end; None where it shows no top there."""
    out = 1 if side == 'e' else -1
    found = []
    for material, t in tris:
        if not usable(names, material, t) or not all(c['NORMAL'][1] > 0.7 and c['POSITION'][1] >= wall['top'] - 0.6 for c in t):
            continue
        past = [out * (c['POSITION'][0] - wall['at']) for c in t]
        if -1.0 <= min(past) and 0.05 < max(past) <= 1.5 and max(c['POSITION'][2] for c in t) >= wall['hi'] - 1 and min(c['POSITION'][2] for c in t) <= wall['hi'] + 1:
            found.append(max(past))
    return max(found) if found else None


def covered(faces, top):
    """The share of one cell's length by `top` that the faces fill."""
    wide, tall = 10, max(1, int(round(top / 0.1)))
    seen = set()
    for tri in faces:
        (ax, ay), (bx, by), (cx, cy) = ((c['POSITION'][0] * wide, c['POSITION'][1] / top * tall) for c in tri)
        det = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
        if abs(det) < 1e-9:
            continue
        for i in range(max(0, int(min(ax, bx, cx))), min(wide, int(max(ax, bx, cx)) + 1)):
            for k in range(max(0, int(min(ay, by, cy))), min(tall, int(max(ay, by, cy)) + 1)):
                x, y = i + 0.5, k + 0.5
                p = ((by - cy) * (x - cx) + (cx - bx) * (y - cy)) / det
                q = ((cy - ay) * (x - cx) + (ax - cx) * (y - cy)) / det
                if p >= -1e-6 and q >= -1e-6 and p + q <= 1 + 1e-6:
                    seen.add((i, k))
    return len(seen) / (wide * tall)


def outline(tris, u):
    """The points, on a grid of 0.05, where the cut at `u` goes through the triangles."""
    out = set()
    for tri in tris:
        ends = []
        for i in range(3):
            a, b = tri[i]['POSITION'], tri[(i + 1) % 3]['POSITION']
            if (a[0] - u) * (b[0] - u) < 0:
                t = (u - a[0]) / (b[0] - a[0])
                ends.append((a[2] + (b[2] - a[2]) * t, a[1] + (b[1] - a[1]) * t))
        if len(ends) == 2:
            (d0, y0), (d1, y1) = ends
            n = int(math.hypot(d1 - d0, y1 - y0) / 0.025) + 1
            out.update((round((d0 + (d1 - d0) * k / n) / 0.05), round((y0 + (y1 - y0) * k / n) / 0.05)) for k in range(n + 1))
    return out


def cell(facing, names, start, top, thick):
    """The cell [start, start + 1] of a wall as [(material, triangle)] with u from 0 to 1, None where it is not plain: its face fills it, only
    what runs from end to end of it in the wall's thickness and no more than PROUD into the room is taken (a material reaching further, or
    not running the cell's length, is a thing and is left out whole), and its two cut ends are alike."""
    part, things = [], set()
    for material, tri in facing:
        us = [c['POSITION'][0] - start for c in tri]
        if max(us) <= 1e-4 or min(us) >= 1 - 1e-4:
            continue
        poly = [dict(c, POSITION=(c['POSITION'][0] - start,) + tuple(c['POSITION'][1:])) for c in tri]
        for axis, at, keep in ((0, 0.0, 1), (0, 1.0, -1), (1, top + ABOVE, -1)):
            poly = clipped(poly, axis, at, keep)
            if len(poly) < 3:
                break
        if len(poly) < 3 or not fan(poly):
            continue
        if min(c['POSITION'][2] for c in poly) < -PROUD - EPS:
            things.add(material)
        part.append((material, poly))
    # what does not run from end to end of the cell (a picture, a pot on a shelf) is a thing on the wall too
    for material in {m for m, _ in part}:
        us = [c['POSITION'][0] for m, poly in part if m == material for c in poly]
        if min(us) > 0.01 or max(us) < 0.99:
            things.add(material)
    found = []
    for material, poly in part:
        if material in things:
            continue
        for axis, at, keep in ((2, -PROUD - EPS, 1), (2, thick + EPS, -1)):
            poly = clipped(poly, axis, at, keep)
            if len(poly) < 3:
                break
        for tri in fan(poly) if len(poly) >= 3 else ():
            if all(c['NORMAL'][2] > 0.5 for c in tri):      # its outer face would look south once placed
                continue
            if all(abs(c['NORMAL'][0]) > 0.9 for c in tri) and any(all(abs(c['POSITION'][0] - end) < 1e-4 for c in tri) for end in (0.0, 1.0)):
                continue      # the wall's own end: between two cells it is not seen
            found.append((material, tri))
    face = [t for _, t in found if all(c['NORMAL'][2] < -0.7 for c in t) and max(c['POSITION'][2] for c in t) <= 0.1]
    if not face or covered(face, top) < 0.9:
        return None
    triangles_ = [t for _, t in found]
    first, last = outline(triangles_, 0.001), outline(triangles_, 0.999)
    if len(first & last) < 0.9 * len(first | last):
        return None
    return found


def plain(tris, names, side, wall, thick):
    """The plain cell of a side's wall to lay: the fewest materials (no window), then the southmost (on the north wall: nearest a corner);
    None where no cell is plain."""
    if side == 'n':
        starts = [(min(x - wall['lo'], wall['hi'] - x - 1), -x - 1.0) for x in range(math.floor(wall['lo'] + 0.01), math.ceil(wall['hi'] - 0.01))]
    else:
        starts = [(k, wall['hi'] - k - 1) for k in range(24) if wall['hi'] - k - 1 > wall['lo'] - 0.5]
    facing = []
    for material, t in tris:
        if not usable(names, material, t):
            continue
        t = framed(t, side, wall['at'])
        ds = [c['POSITION'][2] for c in t]
        if max(ds) >= -PROUD - EPS and min(ds) <= thick + EPS:
            facing.append((material, t))
    best = None
    for order, start in starts:
        found = cell(facing, names, start, wall['top'], thick)
        if found:
            key = len({m for m, _ in found}), order
            if best is None or key < best[0]:
                best = key, found
    return best and best[1]


def whole(tris, names, side, edge):
    """A wall with no plain cell, taken whole: the materials that make a quarter or more of its face, with what lies in its thickness along
    three quarters or more of its run, what stands in front left out; (triangles in the wall's frame with u from 0, length, top), None where
    there is no wall. Turned half round about the middle of its run it looks north (a side wall: a quarter)."""
    axis, sign = INTO[side]
    near, far = (edge - 3.5, edge + 0.5) if side in 'wn' else (edge - 0.5, edge + 3.5)

    def inside(t):
        return all(near - 1e-4 <= c['POSITION'][axis] <= far + 1e-4 for c in t)

    weight = {}
    for material, t in tris:
        if usable(names, material, t) and inside(t) and max(c['POSITION'][1] for c in t) >= TALL and sum(sign * c['NORMAL'][axis] for c in t) > 1.5:
            weight[material] = weight.get(material, 0.0) + area(t)
    mine = {m for m, a in weight.items() if a >= sum(weight.values()) / 4}
    if not mine:
        return None
    part = [(m, t) for m, t in tris if m in mine and inside(t)]
    deep = [c['POSITION'][axis] for _, t in part for c in t]
    along = [c['POSITION'][2 - axis] for _, t in part for c in t]
    back, front = (min(deep), max(deep)) if sign > 0 else (max(deep), min(deep))
    low, high = min(along), max(along)
    reach = sorted((back, front + sign * PROUD))
    others = {}
    for m, t in tris:
        if m not in mine and usable(names, m, t) and all(reach[0] - 1e-4 <= c['POSITION'][axis] <= reach[1] + 1e-4 for c in t):
            if all(low - 1e-4 <= c['POSITION'][2 - axis] <= high + 1e-4 for c in t):
                others.setdefault(m, []).append(t)
    for m, found in others.items():
        spans, got, past = sorted((min(c['POSITION'][2 - axis] for c in t), max(c['POSITION'][2 - axis] for c in t)) for t in found), 0.0, low
        for a, b in spans:
            got, past = got + max(0.0, b - max(a, past)), max(past, b)
        if got >= 0.75 * (high - low):
            part += [(m, t) for t in found]
    out, start = [], -high if side == 'n' else low
    for m, t in part:
        t = framed(t, side, front)
        if all(c['NORMAL'][2] > 0.5 for c in t):
            continue
        out.append((m, [dict(c, POSITION=(c['POSITION'][0] - start,) + tuple(c['POSITION'][1:])) for c in t]))
    return out, high - low, max(c['POSITION'][1] for _, t in out for c in t)


def lines_of(cells, ways):
    """(made_rooms.south_lines of the room, {(column, line)} open to the dark): the wall stands on the low near wall's own line, the line of
    most columns, though a way out's mat sticks a row past it (seen turned south as a black trench between the two walls). `ways`: the cells
    of the ways out to the south. A floor that reaches further south anywhere else keeps the wall past it."""
    lines = made_rooms.south_lines(cells)
    if not lines:
        return lines, set()
    last = {x: z for z, row in enumerate(cells) for x, c in enumerate(row) if c in '.~'}
    opened = set()
    for line in set(lines.values()):
        columns = [x for x in lines if lines[x] == line and x in last]
        ends = [last[x] + 1 for x in columns]
        most = max(set(ends), key=lambda end: (ends.count(end), end))
        out = [x for x in columns if last[x] + 1 > most]
        if most < line and all(last[x] == most and any(abs(x - w) <= 1 for w, _ in ways) for x in out):
            lines.update({x: most for x in lines if lines[x] == line})
            opened |= {(x, most) for x in out}
    # a column whose floor ends early under furniture: the low wall goes on behind it (a wall of its own there left black slits)
    mine = [lines[x] for x in last]
    main = max(set(mine), key=lambda line: (mine.count(line), line))
    lines.update({x: main for x, line in lines.items() if line < main and all(x < len(cells[z]) and cells[z][x] == '#' for z in range(line, main))})
    return lines, opened | {(x, z + 1) for x, z in ways if lines.get(x) == z + 1}


def running(piece):
    """{material: how far its picture runs in one cell along the wall}, from the faces that look north (the middle of them all)."""
    found = {}
    for material, tri in piece:
        if not all(c['NORMAL'][2] < -0.7 for c in tri):
            continue
        (ax, ay, au), (bx, by, bu), (cx, cy, cu) = ((c['POSITION'][0], c['POSITION'][1], c['TEXCOORD_0'][0]) for c in tri)
        det = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay)
        if abs(det) > 1e-6:
            found.setdefault(material, []).append(((bu - au) * (cy - ay) - (cu - au) * (by - ay)) / det)
    return {material: sorted(all_)[len(all_) // 2] for material, all_ in found.items()}


def repeating(tris):
    """The materials whose own faces in the room read their picture to its edge or past it, or nearly the whole of it: a picture that
    repeats. The rest wear a part cut from a sheet (the Centers' window frames), which keeps its place in every cell."""
    spans = {}
    for material, tri in tris:
        us = [c['TEXCOORD_0'][0] for c in tri if 'TEXCOORD_0' in c]
        if us:
            low, high = spans.get(material, (us[0], us[0]))
            spans[material] = min(low, *us), max(high, *us)
    return {material for material, (low, high) in spans.items() if low <= 0.01 or high >= 0.99 or high - low >= 0.9}


FOOT = 0.95      # a side with no face under this at the cut has no outline to follow (CELADON's gym: a hedge)


def fronts(faces, x0, x1, tall, line):
    """[(from, to, z)] up a way out `tall` high: the nearest of `faces` (triangles that look into the room) within [x0, x1] at each
    height, a height with none taking the nearest height's; one straight edge at `line` where no face stands at the foot."""
    spans = []
    for t in faces:
        poly = clipped(clipped(t, 0, x0, 1), 0, x1, -1)
        if len(poly) >= 3:
            ys = [c['POSITION'][1] for c in poly]
            if max(ys) - min(ys) > 1e-4:
                spans.append((min(ys), max(ys), min(c['POSITION'][2] for c in poly)))
    if not spans or min(low for low, _, _ in spans) >= FOOT:
        return [(0, tall, line)]
    cuts = sorted({0, tall, *(y for low, high, _ in spans for y in (low, high) if 1e-3 < y < tall - 1e-3)})
    bands = []
    for low, high in zip(cuts, cuts[1:]):
        middle = (low + high) / 2
        bands.append((low, high, min((z for a, b, z in spans if a <= middle <= b), default=None)))
    found = [(low, high, z) for low, high, z in bands if z is not None]
    out = []
    for low, high, z in bands:
        if z is None:      # the gap is halved between the heights beside it
            below = next((f for f in reversed(found) if f[1] <= low + 1e-6), None)
            above = next((f for f in found if f[0] >= high - 1e-6), None)
            middle = (low + high) / 2
            parts = [(low, middle, below[2]), (middle, high, above[2])] if below and above else [(low, high, (below or above)[2])]
        else:
            parts = [(low, high, z)]
        for part in parts:
            if out and abs(out[-1][2] - part[2]) < 1e-3:
                out[-1] = (out[-1][0], part[1], out[-1][2])
            else:
                out.append(part)
    return out


def add(data, zone, door_tall=DOOR):
    """`data` (models/<zone>.glb) with the room's fourth wall, or as it is: no room or gate house, under the sky, water to the south, or no box
    (no black sheet, no wall to copy). The fourth wall is the plainest wall the room has: a plain cell of the west wall, of the east, of the
    north turned half round; where no cell is plain, the north wall whole (a room with none: the longer side wall)."""
    if zone.get('kind') not in ('room', 'gate') or zone.get('sky'):
        return data
    cells = zone.get('cells') or []
    lines, doors = lines_of(cells, {tuple(c) for d in zone.get('doors', []) if d.get('dir') == 'south' for c in d['cells']})
    if not lines:
        return data
    j, binary = read(data)
    names = [m.get('name', '') for m in j.get('materials', [])]
    black = next((i for i, n in enumerate(names) if BLACK in n), None)
    if black is None:
        return data
    tris = triangles(j, binary)
    first, last = min(lines), max(lines)
    top_row = min(z for z, row in enumerate(cells) for c in row if c in '.~')
    edges = dict(w=first, e=last + 1, n=top_row)
    walls = {side: plane(tris, names, side, edges[side]) for side in 'wen'}
    source = piece = None
    for side in 'wen':
        wall = walls[side]
        if not wall:
            continue
        thick = 1.0
        row = None if side == 'n' else side_wall(zone, side == 'w')
        if row and abs(row['z'] - wall['hi']) <= 0.5:
            thick = max(0.0, wall['at'] - row['from'] if side == 'w' else row['to'] - wall['at'])
        piece = plain(tris, names, side, wall, thick)
        if piece:
            source, length, high = side, 1.0, wall['top']
            break
    if source is None:
        found = whole(tris, names, 'n', top_row)
        if not found:
            sides = [(f[1], side, f) for side in 'we' for f in [whole(tris, names, side, edges[side])] if f]
            found = max(sides, key=lambda s: s[0])[2] if sides else None
        if not found:
            return data
        source = 'whole'
        piece, length, high = found
    height = max(high, max((c['POSITION'][1] for m, t in tris if m == black for c in t), default=0))
    door_tall = min(door_tall, height - 0.1)
    left = walls['w']['at'] if walls['w'] else float(first)
    right = walls['e']['at'] if walls['e'] else float(last + 1)
    new = {}      # material -> triangles

    def lay(material, corners):
        new.setdefault(material, []).append(corners)

    def line_of(column):
        return lines[min(max(column, first), last)]

    def south(material, tri, line):
        """A triangle of the wall in place, cut open to door height over the ways out."""
        parts = [(tri, False)]
        for x, at_line in sorted(doors):
            if at_line != line:
                continue
            cut = []
            for t, done in parts:
                xs = [c['POSITION'][0] for c in t]
                if done or max(xs) <= x + 1e-4 or min(xs) >= x + 1 - 1e-4:
                    cut.append((t, done))
                    continue
                middle = clipped(clipped(t, 0, x, 1), 0, x + 1, -1)
                for out, inner in ((clipped(t, 0, x, -1), False), (clipped(t, 0, x + 1, 1), False), (clipped(middle, 1, door_tall, 1), True)):
                    cut += [(f, inner) for f in fan(out)] if len(out) >= 3 else []
            parts = cut
        for t, _ in parts:
            lay(material, t)

    # the wall's face may stand behind its own line (a panel in its frame): the side walls and the south wall run that far past their
    # meeting, or each stops short of the other's face and a slit shows the dark up the corner
    over = max([c['POSITION'][2] for _, t in piece for c in t if all(v['NORMAL'][2] < -0.7 for v in t) and c['POSITION'][2] <= 0.1] + [0.0]) if source != 'whole' else 0.0      # (rough rock is thick and uneven: left as it was)
    wraps = repeating(tris)
    run = {material: du for material, du in running(piece).items() if material in wraps}

    def on(material, tri, k):
        """The piece's picture `k` cells further along the wall, so that the laid lengths show one run of it."""
        du = run.get(material, 0.0) * k
        return [dict(c, TEXCOORD_0=(c['TEXCOORD_0'][0] + du, c['TEXCOORD_0'][1])) for c in tri] if du else tri

    def placed(material, tri, offset, line):
        return [dict(c, POSITION=(offset + c['POSITION'][0], c['POSITION'][1], line + c['POSITION'][2])) for c in on(material, tri, offset)]

    if source == 'whole':
        # the run keeps its own place; a side wall begins at the west face and is begun again where the south is longer
        xs = [c['POSITION'][0] for _, t in piece for c in t]
        own = found_low = None
        north = walls['n'] is not None or whole(tris, names, 'n', top_row) is not None
        if north:
            found_low = min(c['POSITION'][0] for m, t in tris for c in t if usable(names, m, t) and m in {p[0] for p in piece} and top_row - 3.5 - 1e-4 <= c['POSITION'][2] <= top_row + 0.5)
            start = found_low - min(xs)
            start -= length * max(0, math.ceil((start + min(xs) - left) / length - 1e-6))      # on to the west face, and past the east one
            offsets = [start + k * length for k in range(max(1, math.ceil((right - start) / length - 1e-6)))]
        else:
            offsets = [left + k * length for k in range(max(1, math.ceil((right - left) / length - 1e-6)))]
        for offset in offsets:
            line = line_of(math.floor(offset + length / 2))
            for material, tri in piece:
                poly = clipped(clipped(placed(material, tri, offset, line), 0, left - over, 1), 0, right + over, -1)
                for f in fan(poly) if len(poly) >= 3 else ():
                    south(material, f, line)
    else:
        for x in range(math.floor(left - over + 1e-4), math.ceil(right + over - 1e-4)):
            line = line_of(x)
            for material, tri in piece:
                poly = clipped(clipped(placed(material, tri, x, line), 0, left - over, 1), 0, right + over, -1)
                for t in fan(poly) if len(poly) >= 3 else ():
                    south(material, t, line)
    # a side wall that stops short of the south line is carried on to it with a length of the south wall's own piece
    for side in 'we':
        wall = walls[side]
        if not wall:
            continue
        line = lines[first if side == 'w' else last]
        z, sign, at = wall['hi'], 1 if side == 'w' else -1, wall['at']
        deep = depth(tris, names, side, wall)      # the piece turned to the side is no deeper than this wall (BUG-5e1a7c5d: a loose plate)
        while z < line + over - 1e-6:
            step = min(1.0, length, line + over - z)
            for material, tri in piece:
                poly = clipped(on(material, tri, z - wall['hi']), 0, step, -1)
                if deep and len(poly) >= 3:
                    poly = clipped(poly, 2, deep, -1)
                for t in fan(poly) if len(poly) >= 3 else ():
                    out = [dict(c, POSITION=(at - sign * c['POSITION'][2], c['POSITION'][1], z + c['POSITION'][0]),
                                NORMAL=(-sign * c['NORMAL'][2], c['NORMAL'][1], c['NORMAL'][0])) for c in t]
                    lay(material, out if side == 'w' else out[::-1])
            z += step
        # a material of the side wall may end short of the wall's own end, and the dark showed in the slit (BUG-5e1a7c5d, THREE ISLAND
        # MART): the faces that look into the room also lie BACK along it, a hair behind, so that they show in a gap and nowhere else
        if wall['hi'] < line + over - 1e-6:
            for material, tri in piece:
                if not all(c['NORMAL'][2] < -0.7 for c in tri):
                    continue
                poly = clipped(clipped(on(material, tri, -length), 0, length - BACK, 1), 0, length, -1)
                if deep and len(poly) >= 3:
                    poly = clipped(poly, 2, deep, -1)
                for t in fan(poly) if len(poly) >= 3 else ():
                    out = [dict(c, POSITION=(at - sign * (c['POSITION'][2] + 0.005), c['POSITION'][1], wall['hi'] + c['POSITION'][0] - length),
                                NORMAL=(-sign * c['NORMAL'][2], c['NORMAL'][1], c['NORMAL'][0])) for c in t]
                    lay(material, out if side == 'w' else out[::-1])

    def quad(corners, normal):
        four = [dict(POSITION=p, NORMAL=normal, TEXCOORD_0=(0.0, 0.0), COLOR_0=(1.0, 1.0, 1.0, 1.0)) for p in corners]
        lay(black, [four[0], four[1], four[2]])
        lay(black, [four[0], four[2], four[3]])

    # each black side begins, at every height, at the wall's own front there, a hair inside the opening, and the ceiling at the front
    # at door height (BUG-5e1a7c5d, VIRIDIAN: from the wall's deepest face a gap showed with a white wedge in it)
    faces = [t for material, tris_ in new.items() if material != black for t in tris_ if all(c['NORMAL'][2] < -0.7 for c in t)]

    for x, line in sorted(doors):
        tall, face = door_tall, line + over
        first_, last_ = x, x      # the opening's own two cuts
        while (first_ - 1, line) in doors:
            first_ -= 1
        while (last_ + 1, line) in doors:
            last_ += 1
        west = fronts(faces, first_ - 0.02, first_ - 0.001, tall, face)
        east = fronts(faces, last_ + 1.001, last_ + 1.02, tall, face)
        middle = min(west[-1][2], east[-1][2])
        quad([(x + 1, 0, line + 1), (x, 0, line + 1), (x, tall, line + 1), (x + 1, tall, line + 1)], (0, 0, -1))
        quad([(x, tall, west[-1][2] if x == first_ else middle), (x + 1, tall, east[-1][2] if x == last_ else middle), (x + 1, tall, line + 1), (x, tall, line + 1)], (0, -1, 0))
        if x == first_:
            for low, high, z in west:
                quad([(x + UNDER, low, line + 1), (x + UNDER, low, z), (x + UNDER, high, z), (x + UNDER, high, line + 1)], (1, 0, 0))
        if x == last_:
            end = x + 1 - UNDER
            for low, high, z in east:
                quad([(end, low, z), (end, low, line + 1), (end, high, line + 1), (end, high, z)], (-1, 0, 0))
    # the black over the wall begins behind the wall's own top, which showed through it where the two lay 0.004 apart
    caps = [t for material, tris_ in new.items() if material != black for t in tris_
            if all(c['NORMAL'][1] > 0.7 and c['POSITION'][1] >= height - 0.05 for c in t)]

    def behind(x0, x1, z):
        """How far past the line `z` the added wall's top covers [x0, x1]; 0 where it does not cover it."""
        part = []
        for t in caps:
            poly = clipped(clipped(t, 0, x0, 1), 0, x1, -1)
            for f in fan(poly) if len(poly) >= 3 else ():
                part.append([dict(POSITION=((c['POSITION'][0] - x0) / (x1 - x0), c['POSITION'][2] - z)) for c in f])
        deep = max((c['POSITION'][1] for t in part for c in t), default=0)
        return deep if deep > 0 and covered(part, deep) >= 0.9 else 0

    for x in range(math.floor(left + 1e-4) - made_rooms.ROUND, math.ceil(right - 1e-4) + made_rooms.ROUND):
        z = line_of(x)
        ends = sorted({x, x + 1, *(e for e in (left - over, right + over) if x + 1e-4 < e < x + 1 - 1e-4)})
        for x0, x1 in zip(ends, ends[1:]):
            start = z + behind(x0, x1, z)
            quad([(x0, height, z + made_rooms.ROUND), (x1, height, z + made_rooms.ROUND), (x1, height, start), (x0, height, start)], (0, 1, 0))
    # the room's own top and the wall's in one plane fought as a torn pale patch (BUG-5e1a7c5d, SILPH CO.): the added one gives way
    for material, tris_ in new.items():
        if material != black:
            new[material] = [[dict(c, POSITION=(c['POSITION'][0], c['POSITION'][1] - UNDER, c['POSITION'][2])) for c in t]
                             if all(c['NORMAL'][1] > 0.7 for c in t) else t for t in tris_]
    return append(j, binary, give_way(tris, new))


def _over(a, b):
    """The area two triangles of one plane share, each [(u, v)] * 3."""
    turn = lambda p: (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0])
    out, b = list(a), b if turn(b) > 0 else b[::-1]
    for i in range(3):
        (ax, ay), (bx, by) = b[i], b[(i + 1) % 3]
        side = [(bx - ax) * (y - ay) - (by - ay) * (x - ax) for x, y in out]
        kept = []
        for n, p in enumerate(out):
            q, here, there = out[(n + 1) % len(out)], side[n], side[(n + 1) % len(out)]
            if here >= 0:
                kept.append(p)
            if here * there < 0:
                k = here / (here - there)
                kept.append((p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k))
        out = kept
        if not out:
            return 0.0
    return abs(sum(out[i - 1][0] * out[i][1] - out[i][0] * out[i - 1][1] for i in range(len(out)))) / 2


def _plane_of(tri):
    """(axis, way, at, [(u, v)]) of a face that lies in a plane across one axis; None for another."""
    at = [c['POSITION'] for c in tri]
    for axis in range(3):
        normal = tri[0]['NORMAL'][axis]
        if abs(normal) > 0.7 and max(p[axis] for p in at) - min(p[axis] for p in at) < 1e-3:
            flat = [tuple(p[k] for k in range(3) if k != axis) for p in at]
            return axis, 1 if normal > 0 else -1, sum(p[axis] for p in at) / 3, flat
    return None


def give_way(tris, new):
    """`new` with no face in the plane of another that looks the same way (BUG-5e1a7c5d: hatched stripes on a fourth wall's top, two
    faces in one plane): a face of the fourth wall that would share one with the room's, or with one laid before it, lies UNDER behind."""
    planes = {}      # (axis, way, bin) -> [(at, triangle in the plane)]
    bin_of = lambda at: int(math.floor(at / NEAR))

    def taken(axis, way, at, flat):
        for k in (-1, 0, 1):
            for other, there in planes.get((axis, way, bin_of(at) + k), ()):
                if abs(other - at) < NEAR and all(min(max(p[n] for p in flat), max(p[n] for p in there)) - max(min(p[n] for p in flat), min(p[n] for p in there)) > 1e-4 for n in (0, 1))\
                        and _over(flat, there) > 1e-4:
                    return True
        return False

    def keep(axis, way, at, flat):
        planes.setdefault((axis, way, bin_of(at)), []).append((at, flat))

    for _, tri in tris:
        found = _plane_of(tri)
        if found:
            keep(*found)
    out = {}
    # the last laid is looked at first and keeps its place: a board laid over a wall's face still shows over it
    for material, laid in reversed(list(new.items())):
        for tri in reversed(laid):
            found = _plane_of(tri)
            if found:
                axis, way, at, flat = found
                moved = 0
                while moved < 8 and taken(axis, way, at - way * UNDER * moved, flat):
                    moved += 1
                if moved:
                    tri = [dict(c, POSITION=tuple(v - way * UNDER * moved if k == axis else v for k, v in enumerate(c['POSITION']))) for c in tri]
                keep(axis, way, at - way * UNDER * moved, flat)
            out.setdefault(material, []).append(tri)
    return out


def append(j, binary, new):
    """The glb with `new` {material: triangles} as one mesh more, each material a copy under its name with the mark."""
    primitives = []
    marked = {}

    def accessor(rows, width, component, target, minmax=False):
        flat = [v for row in rows for v in row]
        data = struct.pack('<%d%s' % (len(flat), 'f' if component == 5126 else 'I'), *flat)
        binary.extend(b'\0' * (-len(binary) % 4))
        j['bufferViews'].append(dict(buffer=0, byteOffset=len(binary), byteLength=len(data), target=target))
        binary.extend(data)
        a = dict(bufferView=len(j['bufferViews']) - 1, componentType=component, count=len(rows), type={1: 'SCALAR', 2: 'VEC2', 3: 'VEC3', 4: 'VEC4'}[width])
        if minmax:
            a['min'], a['max'] = [min(r[c] for r in rows) for c in range(width)], [max(r[c] for r in rows) for c in range(width)]
        j['accessors'].append(a)
        return len(j['accessors']) - 1

    for material, tris in sorted(new.items()):
        source = next(p for m in j['meshes'] for p in m['primitives'] if p.get('material') == material)
        if material not in marked:
            copy = json.loads(json.dumps(j['materials'][material]))
            copy['name'] = copy.get('name', '') + MARK
            j['materials'].append(copy)
            marked[material] = len(j['materials']) - 1
        verts = [c for t in tris for c in t]
        attributes = {}
        for name, i in source['attributes'].items():
            width = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[j['accessors'][i]['type']]
            rows = [tuple(v.get(name) or (1.0,) * width) for v in verts]
            attributes[name] = accessor(rows, width, 5126, 34962, name == 'POSITION')
        primitives.append(dict(attributes=attributes, indices=accessor([(i,) for i in range(len(verts))], 1, 5125, 34963), material=marked[material]))
    j['meshes'].append(dict(primitives=primitives))
    j['nodes'].append(dict(mesh=len(j['meshes']) - 1, name='fourthwall'))
    j['scenes'][j.get('scene', 0)]['nodes'].append(len(j['nodes']) - 1)
    return write(j, binary)
