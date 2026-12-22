"""The harbour rooms made by rule (reports/design-harbour-rooms-1222.md, D-1389): a room with FireRed's `island_harbor` tileset is a quay hall. Its wall and window
stay with the gate model; the quay (floor, rails, sea, rocks, gangway, ferry) is Let's Go's own harbour, laid on FireRed's cells."""
import json
import struct


def rail_lines(cells):
    """(bars, posts) of the rail over FireRed's `cells`: a bar between every two that touch along a side (first cell in reading order first), a post where the line
    ends or turns: every cell whose neighbours are not exactly two on opposite sides."""
    have = {tuple(c) for c in cells}
    order = lambda c: (c[1], c[0])
    bars = [(c, d) for c in sorted(have, key=order) for d in ((c[0] + 1, c[1]), (c[0], c[1] + 1)) if d in have]
    posts = []
    for x, z in sorted(have, key=order):
        near = [(dx, dz) for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)) if (x + dx, z + dz) in have]
        if not (len(near) == 2 and near[0][0] == -near[1][0] and near[0][1] == -near[1][1]):
            posts.append((x, z))
    return bars, posts


def bars_of(run, every):
    """The bars of one run among all rail cells: those whose first cell in reading order is the run's, so a bar to the next run is laid once."""
    mine = {tuple(c) for c in run}
    return [b for b in rail_lines(every)[0] if b[0] in mine]


def _glb(path):
    with open(path, 'rb') as f:
        data = f.read()
    n = struct.unpack('<I', data[12:16])[0]
    return json.loads(data[20:20 + n]), data[20 + n + 8:]


def _write(path, j, binary):
    text = json.dumps(j, separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    binary = bytes(binary) + b'\0' * (-len(binary) % 4)
    with open(path, 'wb') as f:
        f.write(struct.pack('<4sII', b'glTF', 2, 12 + 8 + len(text) + 8 + len(binary)))
        f.write(struct.pack('<I4s', len(text), b'JSON') + text)
        f.write(struct.pack('<I4s', len(binary), b'BIN\0') + binary)


def placed(out, parts):
    """A glb of copies of other glbs, each at its own place: `parts` = [(path, (x, y, z), quarter turn about y)]. Each source is taken once (its meshes, pictures and
    materials) and stood as often as asked."""
    merged = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[])])
    lists = ('buffers', 'bufferViews', 'accessors', 'images', 'samplers', 'textures', 'materials', 'meshes', 'nodes')
    for key in lists:
        merged[key] = []
    binary, taken = bytearray(), {}
    for path, at, turned in parts:
        if path not in taken:
            j, blob = _glb(path)
            base = {key: len(merged[key]) for key in lists}
            while len(binary) % 4:
                binary.append(0)
            start = len(binary)
            binary += blob
            for v in j.get('bufferViews', []):
                merged['bufferViews'].append(dict(v, buffer=0, byteOffset=start + v.get('byteOffset', 0)))
            for a in j.get('accessors', []):
                merged['accessors'].append(dict(a, bufferView=a['bufferView'] + base['bufferViews']))
            for im in j.get('images', []):
                merged['images'].append(dict(im, bufferView=im['bufferView'] + base['bufferViews']) if 'bufferView' in im else dict(im))
            merged['samplers'] += j.get('samplers', [])
            for t in j.get('textures', []):
                t = dict(t, source=t['source'] + base['images'])
                if 'sampler' in t:
                    t['sampler'] += base['samplers']
                merged['textures'].append(t)
            for m in j.get('materials', []):
                m = json.loads(json.dumps(m))
                for holder in (m, m.get('pbrMetallicRoughness', {})):
                    for key, v in holder.items():
                        if key.endswith('Texture') and isinstance(v, dict):
                            v['index'] += base['textures']
                merged['materials'].append(m)
            for mesh in j.get('meshes', []):
                prims = []
                for p in mesh['primitives']:
                    p = dict(p, attributes={k: v + base['accessors'] for k, v in p['attributes'].items()})
                    if 'indices' in p:
                        p['indices'] += base['accessors']
                    if 'material' in p:
                        p['material'] += base['materials']
                    prims.append(p)
                merged['meshes'].append(dict(mesh, primitives=prims))
            taken[path] = (j, base['meshes'])
        j, mesh0 = taken[path]

        def copy(i):
            node = dict(j['nodes'][i])
            if 'mesh' in node:
                node['mesh'] += mesh0
            if node.get('children'):
                node['children'] = [copy(c) for c in node['children']]
            merged['nodes'].append(node)
            return len(merged['nodes']) - 1
        roots = [copy(i) for i in j['scenes'][j.get('scene', 0)]['nodes']]
        half = turned * 0.7853981633974483
        import math
        merged['nodes'].append(dict(name='placed', translation=list(at), rotation=[0.0, math.sin(half), 0.0, math.cos(half)], children=roots))
        merged['scenes'][0]['nodes'].append(len(merged['nodes']) - 1)
    merged['buffers'] = [dict(byteLength=len(binary) + (-len(binary) % 4))]
    for key in lists:
        if not merged[key]:
            del merged[key]
    _write(out, merged, binary)


# how the game turns a piece of each side (rooms.rs `Side::yaw`), in quarter turns
TURNS = dict(south=0, east=1, north=2, west=3)


def rail_file(out, run, side, every, bar, post):
    """The rail of one run of cells as one piece at its place: in the run's own frame (the game turns it by `side` and sets its middle on the run's middle). `bar`: one
    cell of handrail along x; `post`: its post. Returns the size to declare: the run's cells, width and depth in that frame."""
    mine = sorted((tuple(c) for c in run), key=lambda c: (c[1], c[0]))
    xs, zs = [c[0] for c in mine], [c[1] for c in mine]
    mid = ((min(xs) + max(xs)) / 2, (min(zs) + max(zs)) / 2)
    turn = TURNS[side]
    cos, sin = ((1, 0), (0, 1), (-1, 0), (0, -1))[turn]

    def local(x, z):
        x, z = x - mid[0], z - mid[1]
        return (x * cos - z * sin, 0.0, x * sin + z * cos)
    parts = [(bar, local((a[0] + b[0]) / 2, (a[1] + b[1]) / 2), ((0 if a[1] == b[1] else 1) - turn) % 4) for a, b in bars_of(mine, every)]
    posts = set(rail_lines(every)[1])
    parts += [(post, local(*c), -turn % 4) for c in mine if c in posts]
    placed(out, parts)
    w, d = max(xs) - min(xs) + 1, max(zs) - min(zs) + 1
    return [w, 1.1, d] if turn % 2 == 0 else [d, 1.1, w]


def floor_tile(sheet, tone, out, tiles):
    """The one tile of a sheet of `tiles` (across, down) whose mean colour is nearest `tone` (0..255), written to `out`."""
    from PIL import Image, ImageStat
    pic = Image.open(sheet).convert('RGB')
    w, h = pic.width // tiles[0], pic.height // tiles[1]
    cut = [pic.crop((i * w, k * h, (i + 1) * w, (k + 1) * h)) for k in range(tiles[1]) for i in range(tiles[0])]
    best = min(cut, key=lambda c: sum((a - b) ** 2 for a, b in zip(ImageStat.Stat(c).mean, tone)))
    best.save(out)
    return ImageStat.Stat(best).mean


def tinted(picture, tone, out):
    """`picture` with every pixel scaled so that its mean colour is `tone` (0..255), written to `out`."""
    from PIL import Image, ImageStat
    pic = Image.open(picture).convert('RGBA')
    mean = ImageStat.Stat(pic.convert('RGB')).mean
    bands = [band.point(lambda v, k=t / m if m else 1.0: min(255, int(v * k + 0.5))) for band, t, m in zip(pic.split()[:3], tone, mean)]
    Image.merge('RGBA', bands + [pic.split()[3]]).save(out)
