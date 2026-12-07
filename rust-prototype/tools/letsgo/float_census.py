"""C39: every tree, hedge and boulder Let's Go places sits on the ground the game uses: the census of the imported field scenes.

The game's ground is the map's height grid (`<map>_height.json`, `scenery.ground` in the game). A piece is the triangles of one node of a
scene (`<map>_N.glb` of the manifest, scenery.json) of a standing kind: a tree, a hedge or plant (kind prop, plant material) or a boulder
(a rock material named rock<N>, which outdoors is also drawn into the ground, so only its own node counts). Its base is its lowest point
under its footprint's middle; it floats (or sinks) when that base is more than TOLERANCE off the ground there, after the map's own
offset (the scene's height over the grid, the median over the scene's ground triangles) is taken out.

usage: python float_census.py <assets dir> [--list]     (the folder that holds letsgo/scenery.json)
Prints one line per offender: map, cell, kind, node name, gap. Exit 1 when any piece is off the ground. `census` takes plain pieces
and a ground function and runs anywhere (test_float_census.py).
"""
import json
import os
import re
import statistics
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import scenery_kinds  # noqa: E402

TOLERANCE = 0.05       # tiles
BOULDER = re.compile(r'(^|[|_])rock\d', re.I)
HEDGE = re.compile(r'plant|hedge', re.I)


def piece_kind(material):
    """'tree', 'hedge' or 'boulder' for a material that makes one of these pieces, else None."""
    k = scenery_kinds.kind(material)
    if k == 'tree':
        return 'tree'
    if k == 'prop' and HEDGE.search(material or ''):
        return 'hedge'
    if k == 'rock' and BOULDER.search(material or ''):
        return 'boulder'
    return None


def census(pieces, ground, offset=0.0, tolerance=TOLERANCE):
    """[(kind, name, (x, z), gap)] for every piece more than `tolerance` off the ground. A piece is (kind, name, [vertices]); its base is
    the lowest vertex, its place the middle of the vertices within 0.25 tile of that height, and its gap the base over `ground(x, z)`
    plus `offset`."""
    out = []
    for kind, name, verts in pieces:
        low = min(v[1] for v in verts)
        feet = [v for v in verts if v[1] <= low + 0.25]
        x, z = sum(v[0] for v in feet) / len(feet), sum(v[2] for v in feet) / len(feet)
        gap = low - (ground(x, z) + offset)
        if abs(gap) > tolerance:
            out.append((kind, name, (round(x, 2), round(z, 2)), round(gap, 3)))
    return out


def read_scene(path):
    """([(kind, node name, [vertices])] of the standing pieces, [(x, y, z)] of the ground triangles' vertices), positions in tiles (the scene's
    root node is applied)."""
    b = open(path, 'rb').read()
    jl = struct.unpack('<I', b[12:16])[0]
    j = json.loads(b[20:20 + jl])
    blob = b[20 + jl + 8:]
    scale, move = (1.0, 1.0, 1.0), (0.0, 0.0, 0.0)
    for n in j['nodes']:
        if 'scale' in n or 'translation' in n:
            scale, move = tuple(n.get('scale', scale)), tuple(n.get('translation', move))
            break

    def acc(i):
        a = j['accessors'][i]
        v = j['bufferViews'][a['bufferView']]
        start = v.get('byteOffset', 0) + a.get('byteOffset', 0)
        comp = {'VEC3': 3, 'SCALAR': 1}[a['type']]
        fmt = {5126: 'f', 5123: 'H', 5125: 'I'}[a['componentType']]
        size = struct.calcsize(fmt)
        stride = v.get('byteStride') or size * comp
        return [struct.unpack_from('<' + fmt * comp, blob, start + k * stride) for k in range(a['count'])]

    pieces, ground = [], []
    for n in j['nodes']:
        if 'mesh' not in n:
            continue
        for prim in j['meshes'][n['mesh']]['primitives']:
            mat = j['materials'][prim['material']]['name'] if 'material' in prim else ''
            kind = piece_kind(mat)
            if kind is None and not scenery_kinds.is_ground(mat):
                continue
            pos = [(p[0] * scale[0] + move[0], p[1] * scale[1] + move[1], p[2] * scale[2] + move[2]) for p in acc(prim['attributes']['POSITION'])]
            if kind is None:
                ground.extend(pos)
            else:
                pieces.append((kind, n.get('name', ''), pos))
    return pieces, ground


def map_offset(ground_vertices, ground):
    """The scene's height over the grid: the median, over the ground vertices, of how far each is above the grid there."""
    d = [v[1] - ground(v[0], v[2]) for v in ground_vertices[::7]]
    return statistics.median(d) if d else 0.0


def main(assets, listing=True):
    import terrain
    manifest = json.load(open(os.path.join(assets, 'letsgo', 'scenery.json'), encoding='utf-8'))
    total, bad = 0, 0
    for mid in sorted(manifest):
        hp = os.path.join(assets, 'letsgo', mid + '_height.json')
        if not os.path.exists(hp):
            continue
        hj = json.load(open(hp, encoding='utf-8'))
        ground = lambda x, z, hj=hj: terrain.sample(hj['res'], hj['grid'], x, z)
        for e in manifest[mid].get('scenes', []):
            pieces, gv = read_scene(os.path.join(assets, e['path']))
            if not pieces:
                continue
            off = map_offset(gv, ground)
            total += len(pieces)
            for kind, name, (x, z), gap in census(pieces, ground, off):
                bad += 1
                if listing:
                    print(f'{mid} cell ({round(x)}, {round(z)}) {kind} node {name}: {gap:+.3f} tile(s) off the ground (offset {off:+.3f}, scene {os.path.basename(e["path"])})')
    print(f'float census: {total} tree/hedge/boulder pieces, {bad} more than {TOLERANCE} off the ground')
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1], listing=True))
