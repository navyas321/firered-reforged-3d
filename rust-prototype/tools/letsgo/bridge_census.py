"""C37: every bridge Let's Go draws is ONE bridge: the census of the imported field scenes.

A bridge is drawn from the parts of the bridge materials (scenery_kinds.is_bridge): a deck (is_bridge_deck) and its rails, lamps and
pillars. The census reads every map's scenes (`<map>_N.glb` of the manifest, scenery.json), takes the deck's footprint in tile
coordinates and reports, for each piece of deck, the faults an owner sees in a bridge drawn as two:

  - `jump`:   the middle of the deck moves sideways between two neighbouring slices (two halves registered at different roots, as
              Nugget Bridge was drawn by road024_00 and town004_00 1.5 cells apart);
  - `gap`:    ground (a hole) lies between the deck's two edges in a slice (the strip of grass down the middle);
  - `inner`:  a railing or pillar stands inside the deck, away from both its edges.

usage: python bridge_census.py <assets dir>            (the folder that holds letsgo/scenery.json)
       python bridge_census.py <assets dir> --shots <file.json>   (also writes a top-down picture list, one shot per bridge, for --capture)
Exit 1 when any bridge has a fault. The analysis (`census`) takes plain triangles and runs anywhere (test_bridge_census.py).
"""
import json
import math
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import scenery_kinds  # noqa: E402

STEP = 0.25         # the footprint is made of cells of a quarter tile
SLICE = 1.0         # a slice along the bridge is a tile long
JUMP = 0.5          # tiles: the deck's middle may not move sideways more than this between neighbouring slices
GAP = 0.3           # tiles: a hole this wide between the deck's edges is ground showing through
REACH = 5           # quarter tiles: decks this near are one bridge's (the strip between them is the fault)
EDGE = 1.0          # tiles: a rail, lamp or pillar this far inside both edges of the deck is not an edge's


def read_glb(path):
    """[(material name, [(x, y, z) x 3] per triangle)] of a scene, positions in tiles (the scene's root node is applied)."""
    b = open(path, 'rb').read()
    jl = struct.unpack('<I', b[12:16])[0]
    j = json.loads(b[20:20 + jl])
    off = 20 + jl + 8
    blob = b[off:]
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
        out = []
        for k in range(a['count']):
            p = start + k * stride
            out.append(struct.unpack_from('<' + fmt * comp, blob, p))
        return out

    tris = []
    for m in j['meshes']:
        for prim in m['primitives']:
            name = j['materials'][prim['material']]['name'] if 'material' in prim else ''
            if not scenery_kinds.is_bridge(name):
                continue
            pos = [(p[0] * scale[0] + move[0], p[1] * scale[1] + move[1], p[2] * scale[2] + move[2]) for p in acc(prim['attributes']['POSITION'])]
            idx = [i[0] for i in acc(prim['indices'])] if 'indices' in prim else list(range(len(pos)))
            tris.append((name, [(pos[idx[k]], pos[idx[k + 1]], pos[idx[k + 2]]) for k in range(0, len(idx) - 2, 3)]))
    return tris


def _inside(px, pz, t):
    (ax, _, az), (bx, _, bz), (cx, _, cz) = t
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-9:
        return False
    u = ((bz - cz) * (px - cx) + (cx - bx) * (pz - cz)) / d
    v = ((cz - az) * (px - cx) + (ax - cx) * (pz - cz)) / d
    return u >= -1e-9 and v >= -1e-9 and u + v <= 1 + 1e-9


def footprint(tris):
    """The set of quarter-tile cells (i, j) whose middle an up-facing triangle covers."""
    cells = set()
    for t in tris:
        (ax, ay, az), (bx, by, bz), (cx, cy, cz) = t
        ny = (bz - az) * (cx - ax) - (bx - ax) * (cz - az)      # twice the signed area on the ground: facing is not told by the sign alone
        if abs(ny) < 1e-9:
            continue
        x0, x1 = min(ax, bx, cx), max(ax, bx, cx)
        z0, z1 = min(az, bz, cz), max(az, bz, cz)
        for i in range(int(math.floor(x0 / STEP)), int(math.ceil(x1 / STEP)) + 1):
            for j in range(int(math.floor(z0 / STEP)), int(math.ceil(z1 / STEP)) + 1):
                if _inside((i + 0.5) * STEP, (j + 0.5) * STEP, t):
                    cells.add((i, j))
    return cells


def pieces(cells):
    """Groups of footprint cells, cells within REACH of each other joined (a strip of ground between two decks does not part them)."""
    left, out = set(cells), []
    while left:
        start = left.pop()
        stack, got = [start], {start}
        while stack:
            i, j = stack.pop()
            for di in range(-REACH, REACH + 1):
                for dj in range(-REACH, REACH + 1):
                    n = (i + di, j + dj)
                    if n in left:
                        left.discard(n)
                        got.add(n)
                        stack.append(n)
        out.append(got)
    return out


def census(deck_tris, rail_tris):
    """The bridges of one map: [dict(box=(x0, x1, z0, z1) in tiles, along='x'|'z', faults=[(kind, at tile along the bridge)])].
    Triangles are ((x, y, z) x 3) in tiles."""
    result = []
    for piece in pieces(footprint(deck_tris)):
        if len(piece) < 8:
            continue
        xs = [i for i, _ in piece]
        zs = [j for _, j in piece]
        box = (min(xs) * STEP, (max(xs) + 1) * STEP, min(zs) * STEP, (max(zs) + 1) * STEP)
        along = 'z' if (box[3] - box[2]) >= (box[1] - box[0]) else 'x'
        # (a, c): along the bridge, across it, in quarter tiles
        cells = {((j, i) if along == 'z' else (i, j)) for i, j in piece}
        per = int(round(SLICE / STEP))
        slices = {}
        for a, c in cells:
            slices.setdefault(a // per, set()).add(c)
        faults, last, lo_hi = [], None, {}
        for s in sorted(slices):
            cs = sorted(slices[s])
            lo, hi = cs[0], cs[-1]
            lo_hi[s] = (lo * STEP, (hi + 1) * STEP)
            holes = [(b - a_) for a_, b in zip(cs, cs[1:]) if b - a_ > 1]
            if holes and max(holes) * STEP > GAP:
                faults.append(('gap', s * SLICE))
            mid = (lo + hi + 1) / 2 * STEP
            if last is not None and abs(mid - last) > JUMP:
                faults.append(('jump', s * SLICE))
            last = mid
        lo_hi_s = sorted(lo_hi)
        for t in rail_tris:
            for v in t:
                a, c = (v[2], v[0]) if along == 'z' else (v[0], v[2])
                s = int(math.floor(a / SLICE))
                if s in lo_hi and min(lo_hi_s) < s < max(lo_hi_s):      # the two end slices are the stairs: their posts stand over the ramp
                    lo, hi = lo_hi[s]
                    if lo + EDGE < c < hi - EDGE:
                        faults.append(('inner', s * SLICE))
                        break
        result.append(dict(box=box, along=along, faults=sorted(set(faults))))
    return result


def map_census(assets, scenes):
    """The census of one map's scene files (paths under `assets`)."""
    deck, rail = [], []
    for path in scenes:
        for name, tris in read_glb(os.path.join(assets, path)):
            (deck if scenery_kinds.is_bridge_deck(name) else rail).extend(tris)
    return census(deck, rail)


def main(argv):
    assets = argv[1]
    shots_out = argv[argv.index('--shots') + 1] if '--shots' in argv else None
    manifest = json.load(open(os.path.join(assets, 'letsgo', 'scenery.json'), encoding='utf8'))
    bad, shots, total = 0, [], 0
    for mid, entry in sorted(manifest.items()):
        if not isinstance(entry, dict) or not entry.get('scenes'):
            continue
        scenes = [s['path'] for s in entry['scenes'] if not s.get('fills')]
        found = map_census(assets, scenes)
        for k, b in enumerate(found):
            total += 1
            x0, x1, z0, z1 = b['box']
            faults = ', '.join('%s@%g' % f for f in b['faults'][:6])
            print('%s bridge %d: x %.2f-%.2f z %.2f-%.2f along %s: %s' % (mid, k, x0, x1, z0, z1, b['along'], faults or 'one piece'))
            bad += bool(b['faults'])
            length = max(x1 - x0, z1 - z0)
            shots.append(dict(name='bridge-%s-%d' % (mid, k), map=mid, x=round((x0 + x1) / 2, 2), z=round((z0 + z1) / 2, 2), look=0, pitch=1.45,
                              boom=round(max(14.0, length * 1.15), 1), wait=3))
    print('%d bridge(s), %d with a fault' % (total, bad))
    if shots_out:
        json.dump(shots, open(shots_out, 'w'), indent=1)
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
