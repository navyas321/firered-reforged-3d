"""BUG-5e1a7c5e: a model of Let's Go's draws its own water round a floor, and far on the sides its camera looks to; with the free turn the
other sides show the sheet's end (the S.S. ANNE's deck: 168 cells of sea to the north, 9 to the south). A short side is carried on, flat."""
import json
import struct

FAR = 80      # cells past the floor the camera can see water (a room's camera 6 cells back, the eye 11 over the sea, turned flat: about 72)
SHORT_OF_EDGE = 0.05


def read(data):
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


def _floor(cells):
    walked = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c in '.~']
    if not walked:
        return None
    return [min(x for x, _ in walked), max(x for x, _ in walked) + 1, min(z for _, z in walked), max(z for _, z in walked) + 1]


def _on_line(tri, attribute, at):
    """`attribute` of the triangle's plane at (x, z), its picture's own scale running on."""
    (ax, az), (bx, bz), (cx, cz) = [(v['POSITION'][0], v['POSITION'][2]) for v in tri]
    det = (bx - ax) * (cz - az) - (cx - ax) * (bz - az)
    u = ((at[0] - ax) * (cz - az) - (cx - ax) * (at[1] - az)) / det
    w = ((bx - ax) * (at[1] - az) - (at[0] - ax) * (bz - az)) / det
    return tuple(a + u * (b - a) + w * (c - a) for a, b, c in zip(*(v[attribute] for v in tri)))


def _carried(tris, axis, edge, to):
    """The flat strips from the sheet's straight end at `edge` on `axis` (0 x, 2 z) out to `to`."""
    out = []
    for tri in tris:
        ends = [v for v in tri if abs(v['POSITION'][axis] - edge) <= SHORT_OF_EDGE]
        if len(ends) != 2:
            continue
        def moved(v):
            p = list(v['POSITION'])
            p[axis] = to
            new = dict(v, POSITION=tuple(p))
            for name in v:
                if name.startswith('TEXCOORD'):
                    new[name] = _on_line(tri, name, (p[0], p[2]))
            return new
        a, b = ends
        for quad in ([a, b, moved(b)], [a, moved(b), moved(a)]):
            def turn(t):
                (ax, az), (bx, bz), (cx, cz) = [(v['POSITION'][0], v['POSITION'][2]) for v in t]
                return (bx - ax) * (cz - az) - (bz - az) * (cx - ax)
            out.append(quad if turn(quad) * turn(tri) >= 0 else quad[::-1])
    return out


def add(data, zone):
    """`data` (models/<zone>.glb) with each water sheet (a material `sea_*`) carried out to FAR on a side of a room's floor where it reaches
    less while the opposite side has at least FAR: the camera was made for that sheet, a pond's never."""
    floor = _floor(zone.get('cells') or []) if zone.get('kind') == 'room' else None
    if not floor or b'sea_' not in data[:20 + struct.unpack_from('<I', data, 12)[0]]:
        return data
    j, binary = read(data)
    sheets = {i for i, m in enumerate(j.get('materials', [])) if m.get('name', '').startswith('sea_')}
    all_tris = triangles(j, binary)
    new = {}
    for material in sorted(sheets):
        tris = [t for m, t in all_tris if m == material]
        if not tris:
            continue
        for axis, low, high in ((2, floor[2], floor[3]), (0, floor[0], floor[1])):
            xs = [v['POSITION'][axis] for t in tris for v in t]
            before, after = low - min(xs), max(xs) - high
            for short, other, edge, to in ((before, after, min(xs), low - FAR), (after, before, max(xs), high + FAR)):
                if 0 <= short < FAR <= other:
                    more = _carried(tris, axis, edge, to)
                    tris += more
                    new.setdefault(material, []).extend(more)
    if not new:
        return data
    primitives = []

    def accessor(rows, width, component, target, minmax=False):
        flat = [v for row in rows for v in row]
        blob = struct.pack('<%d%s' % (len(flat), 'f' if component == 5126 else 'I'), *flat)
        binary.extend(b'\0' * (-len(binary) % 4))
        j['bufferViews'].append(dict(buffer=0, byteOffset=len(binary), byteLength=len(blob), target=target))
        binary.extend(blob)
        a = dict(bufferView=len(j['bufferViews']) - 1, componentType=component, count=len(rows), type={1: 'SCALAR', 2: 'VEC2', 3: 'VEC3', 4: 'VEC4'}[width])
        if minmax:
            a['min'], a['max'] = [min(r[c] for r in rows) for c in range(width)], [max(r[c] for r in rows) for c in range(width)]
        j['accessors'].append(a)
        return len(j['accessors']) - 1

    for material, tris in sorted(new.items()):
        source = next(p for m in j['meshes'] for p in m['primitives'] if p.get('material') == material)
        verts = [v for t in tris for v in t]
        attributes = {}
        for name, i in source['attributes'].items():
            width = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[j['accessors'][i]['type']]
            kind = j['accessors'][i]
            rows = [tuple(v.get(name) or (1.0,) * width) for v in verts]
            if kind['componentType'] != 5126:      # a colour kept as whole numbers: as the share it stands for
                full = {5121: 255.0, 5123: 65535.0}[kind['componentType']]
                rows = [tuple(c / full for c in r) for r in rows]
            attributes[name] = accessor(rows, width, 5126, 34962, name == 'POSITION')
        primitives.append(dict(attributes=attributes, indices=accessor([(i,) for i in range(len(verts))], 1, 5125, 34963), material=material))
    j['meshes'].append(dict(primitives=primitives))
    j['nodes'].append(dict(mesh=len(j['meshes']) - 1, name='sea_carried'))
    j['scenes'][j.get('scene', 0)]['nodes'].append(len(j['nodes']) - 1)
    return write(j, binary)
