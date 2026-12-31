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
    """The wall row of the side wall's south end (zones' `wall_faces`), the southmost on the west (or east) half; None where the file has none."""
    half = zone['width'] / 2
    ends = [r for r in zone.get('wall_faces', ()) if r['to'] - r['from'] <= THIN and r['top'] >= TALL and ((r['from'] + r['to']) / 2 < half) == west]
    return max(ends, key=lambda r: r['z']) if ends else None


def wall_named(names):
    """The materials a room's walls wear: those Let's Go names `wall`; every one where it names none so."""
    return {i for i, n in enumerate(names) if 'wall' in n} or set(range(len(names)))


def side_face(zone, tris, names, west):
    """The side wall as the model draws it: the plane of the side's tall faces that look into the room (of the big ones the outermost), from a
    cell behind it; None where the model has none on that side. The zone file's `wall_faces` end row lies on the wall's cap, short of its face
    in a house, and a gate house has none."""
    half, sign, walls = zone['width'] / 2, 1 if west else -1, wall_named(names)
    planes = {}
    for material, t in tris:
        if material not in walls or BLACK in names[material] or not all(sign * c['NORMAL'][0] > 0.9 for c in t):
            continue
        xs, ys, zs = ([c['POSITION'][i] for c in t] for i in range(3))
        if (xs[0] < half) != west or max(ys) < TALL:
            continue
        found = planes.setdefault(round(xs[0], 1), [0.0, 0.0, 0.0, xs[0]])
        found[0] += (max(zs) - min(zs)) * (max(ys) - min(ys))
        found[1], found[2] = max(found[1], max(zs)), max(found[2], max(ys))
    if not planes:
        return None
    most = max(p[0] for p in planes.values())
    _, z, top, x = sorted((p for p in planes.values() if p[0] >= most / 2), key=lambda p: sign * p[3])[0]
    return {'z': z, 'top': top, 'from': x - 1.0, 'to': x} if west else {'z': z, 'top': top, 'from': x, 'to': x + 1.0}


def stretch(tris, names, row, west):
    """(the stretch's triangles in its own frame, the row) of a side wall: u along the wall 0..1, y up, d out of the room from its inner face;
    of the one-cell lengths north of the row's end the one with the fewest materials (no window), the southmost of those. Frame of an east
    wall's stretch is mirrored, so its triangles are wound the other way round."""
    lo, hi, top = row['from'], row['to'], row['top'] + ABOVE
    inner, sign = (hi, 1) if west else (lo, -1)
    best = None
    for k in range(0, 24):
        z1 = row['z'] - k
        z0 = z1 - 1.0
        found = []
        for material, corners in tris:
            if material is None or BLACK in names[material] or max(c['POSITION'][1] for c in corners) <= 0.05:
                continue
            part = corners
            # (its rail and skirting stand a little proud of its face)
            for axis, at, keep in ((0, lo - (EPS if west else PROUD), 1), (0, hi + (PROUD if west else EPS), -1), (2, z0, 1), (2, z1, -1), (1, top, -1)):
                part = clipped(part, axis, at, keep)
                if len(part) < 3:
                    break
            if len(part) < 3:
                continue
            for tri in fan(part):
                if all(sign * c['NORMAL'][0] < -0.5 for c in tri):      # its outer face would look south once turned
                    continue
                if abs(sum(c['NORMAL'][2] for c in tri) / 3) > 0.9 and max(abs(c['POSITION'][2] - z1) for c in tri) < 1e-4:
                    continue      # the wall's own end: between two cells of the stretch it is not seen
                out = []
                for c in tri:
                    x, y, z = c['POSITION']
                    n = c['NORMAL']
                    out.append(dict(c, POSITION=(z - z0, y, sign * (inner - x)), NORMAL=(sign * n[0], n[1], n[2])))
                found.append((material, out if west else out[::-1]))
        face = [c['POSITION'][1] for m, t in found if m in wall_named(names) and all(c['NORMAL'][0] > 0.7 for c in t) for c in t]
        if not face or max(face) < row['top'] - 0.3 or min(face) > 1.0:      # the rail or cap alone is no wall
            if best is not None:
                break
            continue
        kinds = len({m for m, _ in found})
        if best is None or kinds < best[0]:
            best = kinds, found
    return best and best[1]


def add(data, zone, door_tall=made_rooms.DOORWAY):
    """`data` (models/<zone>.glb) with the room's fourth wall, or as it is: no room or gate house, under the sky, water to the south, or no
    side wall to copy."""
    if zone.get('kind') not in ('room', 'gate') or zone.get('sky'):
        return data
    cells = zone.get('cells') or []
    lines = made_rooms.south_lines(cells)
    if not lines:
        return data
    j, binary = read(data)
    names = [m.get('name', '') for m in j.get('materials', [])]
    black = next((i for i, n in enumerate(names) if BLACK in n), None)
    tris = triangles(j, binary)
    walls = {}
    for west in (True, False):
        face, end = side_face(zone, tris, names, west), side_wall(zone, west)
        if face and end:      # the end row says how far the wall runs and how far out it goes
            face.update(z=end['z'], **({'from': min(end['from'], face['from'])} if west else {'to': max(end['to'], face['to'])}))
        walls[west] = face or end
    source = True if walls[True] else False
    if walls[source] is None or black is None:
        return data
    part = stretch(tris, names, walls[source], source)
    if not part:
        return data
    height = max(walls[source]['top'], max((c['POSITION'][1] for m, t in tris if m == black for c in t), default=0))
    first, last = min(lines), max(lines)
    new = {}      # material -> triangles

    def lay(material, corners):
        new.setdefault(material, []).append(corners)

    def move(tri, place, turn, mirror):
        out = [dict(c, POSITION=place(*c['POSITION']), NORMAL=turn(*c['NORMAL'])) for c in tri]
        return out[::-1] if mirror else out

    doors = {(x, z) for d in zone.get('doors', []) if d.get('dir') == 'south' for x, z in d['cells'] if lines.get(x) == z + 1}
    # the south wall: each column's cell of the stretch, turned a quarter to look north
    for x in range(first, last + 1):
        line, way = lines[x], (x, lines[x] - 1) in doors
        for material, tri in part:
            poly = clipped(tri, 1, door_tall, 1) if way else tri
            for t in fan(poly) if way else [poly]:
                lay(material, move(t, lambda u, y, d, x=x, line=line: (x + u, y, line + d), lambda nu, ny, nz: (nz, ny, -nu), False))
    # the side walls carried on to it
    for west in (True, False):
        row = walls[west] or walls[source]
        edge = 'from' if west else 'to'
        if walls[west]:
            end, inner = row['z'], row['to'] if west else row['from']
        else:      # the file has no such end: the source wall's, mirrored about the room's middle
            end, inner = row['z'], zone['width'] - (row['to'] if source else row['from'])
        line = lines[first if west else last]
        z = end
        while z < line - 1e-6:
            length = min(1.0, line - z)
            for material, tri in part:
                sign = 1 if west else -1
                for t in fan(clipped(tri, 0, length, -1)):
                    lay(material, move(t, lambda u, y, d, z=z, inner=inner, sign=sign: (inner - sign * d, y, z + u), lambda nu, ny, nz, sign=sign: (sign * nu, ny, nz), not west))
            z += 1.0

    def quad(corners, normal):
        four = [dict(POSITION=p, NORMAL=normal, TEXCOORD_0=(0.0, 0.0), COLOR_0=(1.0, 1.0, 1.0, 1.0)) for p in corners]
        lay(black, [four[0], four[1], four[2]])
        lay(black, [four[0], four[2], four[3]])

    for x, z in sorted(doors):
        line, tall = z + 1, door_tall
        quad([(x + 1, 0, line + 1), (x, 0, line + 1), (x, tall, line + 1), (x + 1, tall, line + 1)], (0, 0, -1))
        quad([(x, tall, line), (x + 1, tall, line), (x + 1, tall, line + 1), (x, tall, line + 1)], (0, -1, 0))
        if (x - 1, z) not in doors:
            quad([(x, 0, line + 1), (x, 0, line), (x, tall, line), (x, tall, line + 1)], (1, 0, 0))
        if (x + 1, z) not in doors:
            quad([(x + 1, 0, line), (x + 1, 0, line + 1), (x + 1, tall, line + 1), (x + 1, tall, line)], (-1, 0, 0))
    for x in range(first - made_rooms.ROUND, last + made_rooms.ROUND + 1):
        z = lines[min(max(x, first), last)]
        quad([(x, height, z + made_rooms.ROUND), (x + 1, height, z + made_rooms.ROUND), (x + 1, height, z), (x, height, z)], (0, 1, 0))
    return append(j, binary, new)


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
