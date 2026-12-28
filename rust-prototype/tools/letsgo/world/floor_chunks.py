"""BUG-24511ded: a floor tile that never changes, placed a piece a cell, becomes ONE mesh a chunk of CHUNK x CHUNK cells (so that what is
off the picture is still left out). The triangles, picture coordinates and normals are the pieces' own. What the game finds by its place or
changes (a door's or a gate's ground, anything with a state) keeps its own piece: only a bare floor piece (model, at, turn, scale) of a
opaque, one-mesh tile of the ground (nothing above its place, sides below it) no wider than a cell is joined."""
import collections
import hashlib
import json
import math
import os
import struct

CHUNK = 16      # cells a side
LEAST = 16      # a tile placed fewer times in a zone stays as it is
BARE = {'model', 'at', 'turn', 'scale'}
FLAT, WIDE = 0.02, 1.02
KINDS = {5121: 'B', 5123: 'H', 5125: 'I', 5126: 'f'}
SIZE = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}


def read_glb(path):
    with open(path, 'rb') as f:
        data = f.read()
    n = int.from_bytes(data[12:16], 'little')
    return json.loads(data[20:20 + n]), data[28 + n:]


def rows_of(doc, blob, index):
    a = doc['accessors'][index]
    view = doc['bufferViews'][a['bufferView']]
    fmt, k = KINDS[a['componentType']], SIZE[a['type']]
    step = view.get('byteStride') or struct.calcsize(fmt) * k
    at = view.get('byteOffset', 0) + a.get('byteOffset', 0)
    return [struct.unpack_from('<%d%s' % (k, fmt), blob, at + step * i) for i in range(a['count'])]


def tile_of(path):
    """(the tile's glb, its attributes' rows, its indices) where the file is a flat floor tile to be joined, else None."""
    try:
        doc, blob = read_glb(path)
        meshes, nodes = doc.get('meshes', []), doc.get('nodes', [])
        if len(meshes) != 1 or len(meshes[0]['primitives']) != 1 or len(nodes) != 1 or doc.get('animations') or doc.get('skins'):
            return None
        if set(nodes[0]) & {'matrix', 'translation', 'rotation', 'scale', 'children'}:
            return None
        prim = meshes[0]['primitives'][0]
        if doc['materials'][prim['material']].get('alphaMode', 'OPAQUE') != 'OPAQUE':
            return None
        rows = {name: rows_of(doc, blob, i) for name, i in prim['attributes'].items()}
        spread = [max(p[c] for p in rows['POSITION']) - min(p[c] for p in rows['POSITION']) for c in range(3)]
        if max(p[1] for p in rows['POSITION']) > FLAT or spread[0] > WIDE or spread[2] > WIDE:      # ground: nothing of it above its place
            return None
        return doc, rows, [i[0] for i in rows_of(doc, blob, prim['indices'])]
    except (OSError, KeyError, ValueError, IndexError, struct.error):
        return None


def held(pieces):
    """The cells whose ground keeps its own piece: a gate's cells and a door's, and the cells beside them."""
    cells = set()
    for p in pieces:
        if 'gate' in p:
            cells |= {tuple(c) for c in p['gate']}
        if 'door' in p:
            cells.add((math.floor(p['at'][0]), math.floor(p['at'][2])))
    return {(x + dx, z + dz) for x, z in cells for dx, dz in ((0, 0), (1, 0), (-1, 0), (0, 1), (0, -1))}


def turned(v, turn):
    """`v` turned `turn` degrees about the y axis, as a piece's `turn` is."""
    a = math.radians(turn)
    c, s = round(math.cos(a), 9), round(math.sin(a), 9)
    return v[0] * c + v[2] * s, v[1], -v[0] * s + v[2] * c


def joined_glb(doc, rows, indices, places, origin):
    """The bytes of one glb holding the tile at each of `places` (pieces), its points measured from `origin`."""
    out = {name: [] for name in rows}
    faces, per = [], len(rows['POSITION'])
    for n, p in enumerate(places):
        scale, at, turn = p.get('scale', [1, 1, 1]), p['at'], p.get('turn', 0)
        for name, values in rows.items():
            for v in values:
                if name == 'POSITION':
                    w = turned([v[c] * scale[c] for c in range(3)], turn)
                    out[name].append(tuple(w[c] + at[c] - origin[c] for c in range(3)))
                elif name == 'NORMAL':
                    w = turned([v[c] / scale[c] for c in range(3)], turn)
                    long_ = math.sqrt(sum(x * x for x in w)) or 1.0
                    out[name].append(tuple(x / long_ for x in w))
                elif name == 'TANGENT':
                    out[name].append(turned(v[:3], turn) + tuple(v[3:]))
                else:
                    out[name].append(v)
        faces += [i + n * per for i in indices]
    blob, views, accessors, attributes = bytearray(), [], [], {}

    def add(values, component, kind, target, bounds=False):
        fmt = '<%d%s' % (SIZE[kind], KINDS[component])
        while len(blob) % 4:
            blob.append(0)
        start = len(blob)
        for v in values:
            blob.extend(struct.pack(fmt, *v))
        views.append(dict(buffer=0, byteOffset=start, byteLength=len(blob) - start, target=target))
        entry = dict(bufferView=len(views) - 1, componentType=component, count=len(values), type=kind)
        if bounds:
            entry['min'] = [min(v[c] for v in values) for c in range(SIZE[kind])]
            entry['max'] = [max(v[c] for v in values) for c in range(SIZE[kind])]
        accessors.append(entry)
        return len(accessors) - 1

    prim = doc['meshes'][0]['primitives'][0]
    for name, index in prim['attributes'].items():
        source = doc['accessors'][index]
        attributes[name] = add(out[name], source['componentType'], source['type'], 34962, bounds=name == 'POSITION')
        if source.get('normalized'):
            accessors[attributes[name]]['normalized'] = True
    number = add([(i,) for i in faces], 5125, 'SCALAR', 34963)
    made = dict(doc, meshes=[dict(doc['meshes'][0], primitives=[dict(prim, attributes=attributes, indices=number)])],
                accessors=accessors, bufferViews=views, buffers=[dict(byteLength=len(blob))])
    head = json.dumps(made, separators=(',', ':')).encode()
    head += b' ' * (-len(head) % 4)
    blob += b'\0' * (-len(blob) % 4)
    return b''.join([struct.pack('<III', 0x46546C67, 2, 28 + len(head) + len(blob)), struct.pack('<II', len(head), 0x4E4F534A), head,
                     struct.pack('<II', len(blob), 0x004E4942), bytes(blob)])


def join(world, pieces, write, grass=()):
    """(`pieces` with each often placed floor tile's pieces made one a chunk, the new files, how many pieces were joined). `write(path,
    bytes)` writes a file. `grass`: the tall grass cells, whose ground keeps its own piece: the game reads a piece that stands on one as a
    tuft (battle sight), so a chunk must never stand there; each chunk is placed on one of its own tiles, the nearest to its middle."""
    keep = held(pieces) | set(grass)
    groups = collections.defaultdict(list)
    for n, p in enumerate(pieces):
        cell = (math.floor(p['at'][0]), math.floor(p['at'][2]))
        if BARE <= set(p) <= BARE | {'dress'} and cell not in keep:
            groups[p['model'], p.get('dress')].append(n)
    gone, made, files, count = set(), [], set(), 0
    for (model, dress), numbers in sorted(groups.items(), key=lambda g: (g[0][0], str(g[0][1]))):
        tile = len(numbers) >= LEAST and tile_of(os.path.join(world, model))
        if not tile:
            continue
        chunks = collections.defaultdict(list)
        for n in numbers:
            chunks[math.floor(pieces[n]['at'][0]) // CHUNK, math.floor(pieces[n]['at'][2]) // CHUNK].append(n)
        for (cx, cz), there in sorted(chunks.items()):
            mid = (cx * CHUNK + CHUNK / 2, cz * CHUNK + CHUNK / 2)      # the game gives the nearest pieces first
            x, z = min(((pieces[n]['at'][0], pieces[n]['at'][2]) for n in there), key=lambda a: (math.dist(a, mid), a))
            origin = [x, 0, z]
            data = joined_glb(*tile, [pieces[n] for n in there], origin)
            uri = '%s/%s.glb' % (os.path.dirname(model), hashlib.sha256(data).hexdigest()[:24])
            write(os.path.join(world, uri), data)
            made.append(dict(model=uri, at=origin, turn=0, scale=[1, 1, 1], **({'dress': dress} if dress is not None else {})))
            files.add(uri)
            gone |= set(there)
            count += len(there)
    return [p for n, p in enumerate(pieces) if n not in gone] + made, files, count
