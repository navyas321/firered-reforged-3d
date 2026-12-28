"""BUG-24511ded: a model that never changes and is placed often (a tree, a wave piece, a sea rock: several parts) becomes one mesh a
material in each chunk of CHUNK x CHUNK cells, after floor_chunks has taken the flat floor tiles. The triangles, picture coordinates,
normals and colours are the pieces' own, and each material keeps its own mesh (a cut-out or blended one is joined with its like only).
What the game finds by its place or changes (anything with a state, a gate, a door, a `removable` thing), tall grass tufts and a model
that moves keep their own pieces."""
import collections
import hashlib
import json
import math
import os
import struct

from floor_chunks import BARE, CHUNK, KINDS, LEAST, SIZE, held, read_glb, rows_of, turned


def parts_of(path):
    """(the model's glb, [(material, {attribute: rows}, indices, the primitive)] for each primitive drawn) where the file is a
    still model whose nodes stand where the model does, else None."""
    try:
        if os.path.exists(os.path.splitext(path)[0] + '.anim.json'):
            return None
        doc, blob = read_glb(path)
        nodes = [doc['nodes'][n] for n in doc['scenes'][doc.get('scene', 0)]['nodes']]
        if doc.get('animations') or doc.get('skins') or any(set(n) & {'matrix', 'translation', 'rotation', 'scale', 'children'} for n in nodes):
            return None
        out = []
        for node in nodes:
            for prim in doc['meshes'][node['mesh']]['primitives']:
                if 'targets' in prim or prim.get('mode', 4) != 4 or 'indices' not in prim:
                    return None
                rows = {name: rows_of(doc, blob, i) for name, i in prim['attributes'].items()}
                out.append((prim['material'], rows, [i[0] for i in rows_of(doc, blob, prim['indices'])], prim))
        return (doc, out) if out else None
    except (OSError, KeyError, ValueError, IndexError, struct.error):
        return None


def placed(rows, indices, piece, origin):
    """One primitive's rows and indices as `piece` places them, measured from `origin`."""
    scale, at, turn = piece.get('scale', [1, 1, 1]), piece['at'], piece.get('turn', 0)
    mirrored = scale[0] * scale[1] * scale[2] < 0
    out = {}
    for name, values in rows.items():
        if name == 'POSITION':
            out[name] = []
            for v in values:
                w = turned([v[c] * scale[c] for c in range(3)], turn)
                out[name].append(tuple(w[c] + at[c] - origin[c] for c in range(3)))
        elif name == 'NORMAL':
            out[name] = []
            for v in values:
                w = turned([v[c] / scale[c] for c in range(3)], turn)
                long_ = math.sqrt(sum(x * x for x in w)) or 1.0
                out[name].append(tuple(x / long_ for x in w))
        elif name == 'TANGENT':
            out[name] = []
            for v in values:
                w = turned([v[c] * scale[c] for c in range(3)], turn)
                long_ = math.sqrt(sum(x * x for x in w)) or 1.0
                out[name].append(tuple(x / long_ for x in w) + (-v[3] if mirrored else v[3],))
        else:
            out[name] = values
    if mirrored:        # the winding turns over with the model
        indices = [i for k in range(0, len(indices), 3) for i in (indices[k], indices[k + 2], indices[k + 1])]
    return out, indices


def joined_glb(doc, parts, places, origin):
    """The bytes of one glb holding the model at each of `places`, one primitive for each material and set of attributes."""
    groups = {}
    for material, rows, indices, prim in parts:
        kinds = tuple((name, doc['accessors'][i]['componentType'], doc['accessors'][i]['type'], doc['accessors'][i].get('normalized', False))
                      for name, i in sorted(prim['attributes'].items()))
        groups.setdefault((material, kinds), []).append((rows, indices))
    blob, views, accessors, primitives = bytearray(), [], [], []

    def add(values, component, kind, target, bounds=False, normalized=False):
        fmt = '<%d%s' % (SIZE[kind], KINDS[component])
        size = struct.calcsize(fmt)
        while len(blob) % 4:
            blob.append(0)
        start = len(blob)
        pad = b'\0' * (-size % 4) if target == 34962 else b''      # a point's values start every 4 bytes
        for v in values:
            blob.extend(struct.pack(fmt, *v) + pad)
        views.append(dict(buffer=0, byteOffset=start, byteLength=len(blob) - start, target=target, **({'byteStride': size + len(pad)} if pad else {})))
        entry = dict(bufferView=len(views) - 1, componentType=component, count=len(values), type=kind, **({'normalized': True} if normalized else {}))
        if bounds:
            entry['min'] = [min(v[c] for v in values) for c in range(SIZE[kind])]
            entry['max'] = [max(v[c] for v in values) for c in range(SIZE[kind])]
        accessors.append(entry)
        return len(accessors) - 1

    for (material, kinds), members in groups.items():
        out, faces, count = collections.defaultdict(list), [], 0
        for p in places:
            for rows, indices in members:
                moved, order = placed(rows, indices, p, origin)
                for name, values in moved.items():
                    out[name] += values
                faces += [i + count for i in order]
                count += len(rows['POSITION'])
        attributes = {name: add(out[name], component, kind, 34962, name == 'POSITION', normalized) for name, component, kind, normalized in kinds}
        primitives.append(dict(attributes=attributes, indices=add([(i,) for i in faces], 5125, 'SCALAR', 34963), material=material))
    node = doc['nodes'][doc['scenes'][doc.get('scene', 0)]['nodes'][0]]
    made = dict(doc, scene=0, scenes=[dict(nodes=[0])], nodes=[dict(node, mesh=0)], meshes=[dict(primitives=primitives)],
                accessors=accessors, bufferViews=views, buffers=[dict(byteLength=len(blob))])
    head = json.dumps(made, separators=(',', ':')).encode()
    head += b' ' * (-len(head) % 4)
    blob += b'\0' * (-len(blob) % 4)
    return b''.join([struct.pack('<III', 0x46546C67, 2, 28 + len(head) + len(blob)), struct.pack('<II', len(head), 0x4E4F534A), head,
                     struct.pack('<II', len(blob), 0x004E4942), bytes(blob)])


def join(world, pieces, write, grass=()):
    """(`pieces` with each often placed still model's bare pieces made one a chunk, the new files, how many pieces were joined).
    `write(path, bytes)` writes a file. `grass`: the tall grass cells, whose pieces the game reads one by one (battle sight)."""
    keep = held(pieces) | set(grass)
    groups = collections.defaultdict(list)
    for n, p in enumerate(pieces):
        cell = (math.floor(p['at'][0]), math.floor(p['at'][2]))
        if BARE <= set(p) <= BARE | {'dress'} and cell not in keep:
            groups[p['model'], p.get('dress')].append(n)
    gone, made, files, count = set(), [], set(), 0
    for (model, dress), numbers in sorted(groups.items(), key=lambda g: (g[0][0], str(g[0][1]))):
        parts = len(numbers) >= LEAST and parts_of(os.path.join(world, model))
        if not parts:
            continue
        chunks = collections.defaultdict(list)
        for n in numbers:
            chunks[math.floor(pieces[n]['at'][0]) // CHUNK, math.floor(pieces[n]['at'][2]) // CHUNK].append(n)
        for (cx, cz), there in sorted(chunks.items()):
            if len(there) < 2:
                continue
            mid = (cx * CHUNK + CHUNK / 2, cz * CHUNK + CHUNK / 2)      # the game gives the nearest pieces first
            x, z = min(((pieces[n]['at'][0], pieces[n]['at'][2]) for n in there), key=lambda a: (math.dist(a, mid), a))
            origin = [x, 0, z]
            data = joined_glb(*parts, [pieces[n] for n in there], origin)
            uri = '%s/%s.glb' % (os.path.dirname(model), hashlib.sha256(data).hexdigest()[:24])
            write(os.path.join(world, uri), data)
            made.append(dict(model=uri, at=origin, turn=0, scale=[1, 1, 1], **({'dress': dress} if dress is not None else {})))
            files.add(uri)
            gone |= set(there)
            count += len(there)
    return [p for n, p in enumerate(pieces) if n not in gone] + made, files, count
