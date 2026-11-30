"""Read-only reports on what the world shows against what it does (BL-3101, BL-3103, BL-3104; D-260, D-267, D-270).

usage: world_gaps_report.py --world data/world.json --assets <output/assets> --out <report.md> [--json <file>]

What the game places (presentation.rs, scenery_fit.rs): a map with a Let's Go area (assets/letsgo/scenery.json) shows
that area model at the map's origin; its ground is the model's own (overlay false) or FireRed's (overlay true). Every
other outdoor map is dressed per FireRed cell: a kit tree at the even cell of each 2x2 tree block (cells x..x+1,
z..z+1), a cube on any other blocking cell, Let's Go's fence along fence runs, and the house, lab and sign props over
their footprints. A cell (x, z) spans x-0.5..x+0.5 in the world.

(a) Blocked tiles with nothing drawn: a tile whose FireRed collision bits are set ((cell >> 10) & 3), not water or a
    ledge, listed when less than half of it is covered by drawn things more than 0.25 tiles above the ground; and,
    apart, open tiles more than half covered by such things (they look blocked and are open).
(b) Seams: for each connection between imported outdoor maps, tile by tile along the shared edge: the gap between the
    two grounds' edges, the height step, and the ground kind and source on each side.
(c) Doors: for each warp from an outdoor map into an indoor map, the nearest door known from the files (connected parts
    of a node named `inndoor` in the map's area model) and the distance; otherwise "door not known from the file".
"""
import argparse
import json
import math
import os
import struct
import sys

SUB = 4  # samples per tile side when measuring cover
HIGH = 0.25  # a drawn thing counts when more than this above the ground (tiles)
TREE_TILES = {0x0e, 0x0f, 0x1c, 0x1d, 0x1e, 0x1f, 0x14, 0x15, 0x16, 0x17, 0x24, 0x25, 0x26, 0x27, 0x2aa, 0x2ab, 0x2b2, 0x2ba}
RELEASED = ['pallet', 'route1', 'viridian', 'route2', 'route22', 'viridian_forest', 'pewter', 'route3', 'mt_moon_1f']


# ---------------------------------------------------------------- glTF (positions only, node transforms applied)
def mat_mul(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(4)) for j in range(4)] for i in range(4)]


def node_matrix(n):
    if 'matrix' in n:
        m = n['matrix']
        return [[m[c * 4 + r] for c in range(4)] for r in range(4)]
    tx, ty, tz = n.get('translation', [0, 0, 0])
    qx, qy, qz, qw = n.get('rotation', [0, 0, 0, 1])
    sx, sy, sz = n.get('scale', [1, 1, 1])
    r = [[1 - 2 * (qy * qy + qz * qz), 2 * (qx * qy - qz * qw), 2 * (qx * qz + qy * qw)],
         [2 * (qx * qy + qz * qw), 1 - 2 * (qx * qx + qz * qz), 2 * (qy * qz - qx * qw)],
         [2 * (qx * qz - qy * qw), 2 * (qy * qz + qx * qw), 1 - 2 * (qx * qx + qy * qy)]]
    return [[r[0][0] * sx, r[0][1] * sy, r[0][2] * sz, tx], [r[1][0] * sx, r[1][1] * sy, r[1][2] * sz, ty],
            [r[2][0] * sx, r[2][1] * sy, r[2][2] * sz, tz], [0, 0, 0, 1]]


def glb_triangles(path):
    """[(node name path, [(x, y, z) * 3])] for every triangle, in the file's world (no map origin)."""
    b = open(path, 'rb').read()
    n = struct.unpack_from('<I', b, 12)[0]
    j = json.loads(b[20:20 + n])
    bin_start = 20 + n + 8
    def acc(i):
        a = j['accessors'][i]; v = j['bufferViews'][a['bufferView']]
        off = bin_start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
        comp = {'SCALAR': 1, 'VEC3': 3}[a['type']]
        fmt = {5126: 'f', 5125: 'I', 5123: 'H', 5121: 'B'}[a['componentType']]
        size = struct.calcsize(fmt)
        stride = v.get('byteStride', size * comp)
        return [struct.unpack_from('<%d%s' % (comp, fmt), b, off + k * stride) for k in range(a['count'])]
    out = []
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]], '') for r in roots]
    while stack:
        i, parent, names = stack.pop()
        nd = j['nodes'][i]
        m = mat_mul(parent, node_matrix(nd))
        names = names + '/' + nd.get('name', '')
        if 'mesh' in nd:
            for p in j['meshes'][nd['mesh']]['primitives']:
                pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in acc(p['attributes']['POSITION'])]
                idx = [k[0] for k in acc(p['indices'])] if 'indices' in p else list(range(len(pos)))
                for t in range(0, len(idx) - 2, 3):
                    out.append((names, [pos[idx[t]], pos[idx[t + 1]], pos[idx[t + 2]]]))
        for c in nd.get('children', []):
            stack.append((c, m, names))
    return out


# ---------------------------------------------------------------- heights
class Heights:
    def __init__(self, d):
        self.res, self.grid = d['res'], d['grid']
        # Let's Go trees on this map (x, z): the game draws no kit tree within 1.6 tiles of one (lg_tree_near).
        self.trees = [tuple(t[:2]) if isinstance(t, list) else (t['x'], t['z']) for t in d.get('trees', [])]
        self.rows = len(self.grid)
        self.cols = len(self.grid[0]) if self.grid and isinstance(self.grid[0], list) else 0

    def at(self, x, z):
        if not self.cols:
            return 0.0
        r = min(max(int(round((z + 0.5) * self.res)), 0), self.rows - 1)
        c = min(max(int(round((x + 0.5) * self.res)), 0), self.cols - 1)
        return float(self.grid[r][c])


# ---------------------------------------------------------------- cover
def rect_samples(x0, z0, x1, z1):
    """Samples whose centres lie in the world rectangle."""
    out = set()
    for sx in range(math.floor((x0 + 0.5) * SUB), math.ceil((x1 + 0.5) * SUB)):
        for sz in range(math.floor((z0 + 0.5) * SUB), math.ceil((z1 + 0.5) * SUB)):
            cx, cz = (sx + 0.5) / SUB - 0.5, (sz + 0.5) / SUB - 0.5
            if x0 <= cx <= x1 and z0 <= cz <= z1:
                out.add((sx, sz))
    return out


def tri_samples(tri):
    """Samples whose centres fall inside the triangle's footprint (x, z)."""
    (ax, _, az), (bx, _, bz), (cx, _, cz) = tri
    out = set()
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-9:
        return out
    for sx in range(math.floor((min(ax, bx, cx) + 0.5) * SUB), math.ceil((max(ax, bx, cx) + 0.5) * SUB) + 1):
        for sz in range(math.floor((min(az, bz, cz) + 0.5) * SUB), math.ceil((max(az, bz, cz) + 0.5) * SUB) + 1):
            px, pz = (sx + 0.5) / SUB - 0.5, (sz + 0.5) / SUB - 0.5
            l1 = ((bz - cz) * (px - cx) + (cx - bx) * (pz - cz)) / d
            l2 = ((cz - az) * (px - cx) + (ax - cx) * (pz - cz)) / d
            if l1 >= 0 and l2 >= 0 and l1 + l2 <= 1:
                out.add((sx, sz))
    return out


def share_by_tile(samples):
    out = {}
    for sx, sz in samples:
        t = (sx // SUB, sz // SUB)
        out[t] = out.get(t, 0) + 1
    return {t: n / (SUB * SUB) for t, n in out.items()}


def kit_cover(m, lg_trees=()):
    """Samples covered by what the game draws on a kit (or overlay) map from FireRed's cells (see the module text)."""
    w = len(m['tiles'][0]); samples = set()
    props = [p for p in m.get('props', []) if p.get('kind') in ('house', 'lab', 'sign')]
    def covered_by_prop(x, z):
        return any(p['at'][0] <= x < p['at'][0] + p['size'][0] and p['at'][1] <= z < p['at'][1] + p['size'][1] for p in props)
    for p in props:
        samples |= rect_samples(p['at'][0] - 0.5, p['at'][1] - 0.5, p['at'][0] + p['size'][0] - 0.5, p['at'][1] + p['size'][1] - 0.5)
    for z, row in enumerate(m['tiles']):
        for x, ch in enumerate(row):
            mid = m['cells'][z * w + x] & 0x3ff
            if mid in TREE_TILES and not covered_by_prop(x, z):
                tx, tz = x + 0.5, z + 0.5
                if x % 2 == 0 and z % 2 == 0 and not any(math.hypot(a - tx, b - tz) < 1.6 for a, b in lg_trees):
                    samples |= rect_samples(x - 0.5, z - 0.5, x + 1.5, z + 1.5)
            elif ch == 'X' and not covered_by_prop(x, z):
                samples |= rect_samples(x - 0.49, z - 0.49, x + 0.49, z + 0.49)
    return samples


def area_cover(tris, heights):
    samples = set()
    for _, tri in tris:
        top = max(v[1] for v in tri)
        cx, cz = sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3
        ground = heights.at(cx, cz) if heights else 0.0
        if top - ground > HIGH:
            samples |= tri_samples(tri)
    return samples


def blocked_lists(m, samples):
    w = len(m['tiles'][0]); share = share_by_tile(samples)
    blocked, looks = [], []
    for z, row in enumerate(m['tiles']):
        for x, ch in enumerate(row):
            s = round(share.get((x, z), 0.0), 2)
            if ch == 'X' and s < 0.5:
                blocked.append(dict(tile=[x, z], covered=s, metatile=m['cells'][z * w + x] & 0x3ff,
                                    behaviour=m['behaviors'][z * w + x], collision=(m['cells'][z * w + x] >> 10) & 3))
            elif ch in '.pg' and s > 0.5:
                looks.append(dict(tile=[x, z], covered=s, behaviour=m['behaviors'][z * w + x]))
    return blocked, looks


def nearest_drawn(tile, samples):
    best = None
    for sx, sz in samples:
        d = math.hypot((sx + 0.5) / SUB - 0.5 - tile[0], (sz + 0.5) / SUB - 0.5 - tile[1])
        if best is None or d < best:
            best = d
    return round(best, 2) if best is not None else None


# ---------------------------------------------------------------- doors
def door_parts(tris):
    """Connected parts of the triangles under a node named inndoor: their centres (x, z)."""
    pts = [v for names, tri in tris if '/inndoor' in names for v in tri]
    parts = []
    for x, _, z in pts:
        for p in parts:
            if any(math.hypot(x - a, z - b) < 1.0 for a, b in p[::7] or p):
                p.append((x, z)); break
        else:
            parts.append([(x, z)])
    return [(sum(a for a, _ in p) / len(p), sum(b for _, b in p) / len(p)) for p in parts]


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument('--world', required=True)
    ap.add_argument('--assets', required=True, help='the output/assets folder that holds letsgo/scenery.json')
    ap.add_argument('--out', required=True)
    ap.add_argument('--json')
    a = ap.parse_args(argv)
    world = json.load(open(a.world, encoding='utf-8'))
    scenery = json.load(open(os.path.join(a.assets, 'letsgo', 'scenery.json'), encoding='utf-8'))
    maps = {m['id']: m for m in world['maps']}
    outdoor = [m['id'] for m in world['maps'] if not m['indoor']]
    order = [i for i in RELEASED if i in outdoor] + [i for i in outdoor if i not in RELEASED]
    lg = [i for i in order if i in scenery]
    report = dict(letsgo_areas=lg, kit_maps=[i for i in order if i not in scenery], maps={})
    tris_of, heights_of = {}, {}
    for i in lg:
        heights_of[i] = Heights(json.load(open(os.path.join(a.assets, scenery[i]['heights']), encoding='utf-8'))) if scenery[i].get('heights') else None
        tris_of[i] = [t for s in scenery[i]['scenes'] for t in glb_triangles(os.path.join(a.assets, s['path']))]
    for i in order:
        m = maps[i]
        trees = heights_of[i].trees if heights_of.get(i) else ()
        samples = kit_cover(m, trees) if (i not in lg or scenery[i].get('overlay')) else set()
        if i in lg:
            samples |= area_cover(tris_of[i], heights_of[i])
        blocked, looks = blocked_lists(m, samples)
        for b in blocked:
            b['nearest_drawn'] = nearest_drawn(b['tile'], samples)
        doors = door_parts(tris_of[i]) if i in lg else []
        entries = []
        for wp in m['warps']:
            if maps.get(wp['map'], {}).get('indoor'):
                e = dict(tile=wp['at'], to=wp['map'])
                if doors:
                    d = min(doors, key=lambda p: math.hypot(p[0] - wp['at'][0], p[1] - wp['at'][1]))
                    e.update(door=[round(d[0], 2), round(d[1], 2)], tiles_off=round(math.hypot(d[0] - wp['at'][0], d[1] - wp['at'][1]), 2))
                else:
                    e['door'] = 'door not known from the file'
                entries.append(e)
        report['maps'][i] = dict(blocked_not_drawn=blocked, open_looks_blocked=looks, doors=entries)
    # (b) seams: each connection between two outdoor maps, along the shared edge.
    seams = []
    for i in order:
        for c in maps[i]['connections']:
            j = c['map']
            if j not in maps or maps[j]['indoor'] or (j, i) in [(s['a'], s['b']) for s in seams]:
                continue
            seams.append(seam(maps[i], maps[j], c, heights_of, tris_of, scenery))
    report['seams'] = seams
    if a.json:
        json.dump(report, open(a.json, 'w', encoding='utf-8'), indent=1)
    write_markdown(report, a.out)
    print('wrote', a.out)
    return 0


def edge_cells(m, direction):
    w, h = len(m['tiles'][0]), len(m['tiles'])
    return {'up': [(x, 0) for x in range(w)], 'down': [(x, h - 1) for x in range(w)],
            'left': [(0, z) for z in range(h)], 'right': [(w - 1, z) for z in range(h)]}[direction]


def ground_edge(m, mid, heights, tris, overlay):
    """Height of the ground at an edge cell, and how far short of the map's edge the ground ends (0 when FireRed's own
    tiles are the ground)."""
    return (heights.at(*mid) if heights else 0.0)


def seam(a, b, c, heights_of, tris_of, scenery):
    """A connection a -> b in direction c['direction'] with offset c['offset'] (FireRed's map connection)."""
    d = c['direction']
    opposite = {'up': 'down', 'down': 'up', 'left': 'right', 'right': 'left'}[d]
    rows = []
    for (x, z) in edge_cells(a, d):
        if d in ('up', 'down'):
            bx, bz = x - c['offset'], (len(b['tiles']) - 1 if d == 'up' else 0)
        else:
            bx, bz = (len(b['tiles'][0]) - 1 if d == 'left' else 0), z - c['offset']
        if not (0 <= bx < len(b['tiles'][0]) and 0 <= bz < len(b['tiles'])):
            continue
        ha = heights_of[a['id']].at(x, z) if a['id'] in heights_of and heights_of[a['id']] else 0.0
        hb = heights_of[b['id']].at(bx, bz) if b['id'] in heights_of and heights_of[b['id']] else 0.0
        ga = own_ground_gap(a, (x, z), d, tris_of, scenery)
        gb = own_ground_gap(b, (bx, bz), opposite, tris_of, scenery)
        wa, wb = len(a['tiles'][0]), len(b['tiles'][0])
        rows.append(dict(a_tile=[x, z], b_tile=[bx, bz], gap=round(ga + gb, 2), step=round(hb - ha, 2),
                         a_ground=ground_kind(a, x, z, scenery), b_ground=ground_kind(b, bx, bz, scenery),
                         a_metatile=a['cells'][z * wa + x] & 0x3ff, b_metatile=b['cells'][bz * wb + bx] & 0x3ff))
    return dict(a=a['id'], b=b['id'], direction=d, offset=c['offset'], rows=rows)


def own_ground_gap(m, cell, direction, tris_of, scenery):
    """How far the map's own ground stops short of its edge at this cell: 0 for FireRed's ground (it fills every cell);
    for a Let's Go area with its own ground, the distance from the map edge to the outermost low triangle near the cell."""
    i = m['id']
    if i not in scenery or scenery[i].get('overlay'):
        return 0.0
    x, z = cell
    edge = {'up': z - 0.5, 'down': z + 0.5, 'left': x - 0.5, 'right': x + 0.5}[direction]
    best = None
    for _, tri in tris_of[i]:
        for vx, vy, vz in tri:
            near = abs(vx - x) <= 0.5 if direction in ('up', 'down') else abs(vz - z) <= 0.5
            if not near:
                continue
            reach = vz if direction in ('up', 'down') else vx
            gap = (reach - edge) if direction in ('up', 'left') else (edge - reach)
            if best is None or gap < best:
                best = gap
    return max(best, 0.0) if best is not None else float('nan')


def ground_kind(m, x, z, scenery):
    ch = m['tiles'][z][x]
    kind = {'g': 'tall grass', 'p': 'path', 'W': 'water', 'X': 'blocked', 'L': 'ledge'}.get(ch, 'ground')
    i = m['id']
    src = "Let's Go ground" if i in scenery and not scenery[i].get('overlay') else ("FireRed ground" if i in scenery else 'kit ground')
    return f'{kind} ({src})'


def write_markdown(r, out):
    L = ["# World gaps: invisible walls, seams, doors (BL-3101, BL-3103, BL-3104)", "",
         "Only Pallet Town and Route 1 have Let's Go areas; every other outdoor map is kit pieces.", "",
         "- Let's Go areas: " + ", ".join(r['letsgo_areas']), "- Kit pieces: " + ", ".join(r['kit_maps']), "",
         "Made by `rust-prototype/tools/world_gaps_report.py` (read-only) from world.json and the game's assets. "
         "Ground-picture colours are not given: reading them needs each ground triangle's UVs into its picture, which "
         "this tool does not do.", "", "## (a) Blocked, nothing drawn (under half covered)", ""]
    for i, m in r['maps'].items():
        if m['blocked_not_drawn']:
            L.append(f"### {i} ({len(m['blocked_not_drawn'])})")
            L.append("| Tile | Covered | Metatile | Behaviour | Collision | Nearest drawn (tiles) |")
            L.append("|---|---|---|---|---|---|")
            L += [f"| {b['tile']} | {b['covered']} | {b['metatile']:#x} | {b['behaviour']:#x} | {b['collision']} | {b['nearest_drawn']} |" for b in m['blocked_not_drawn']]
            L.append("")
    L += ["## (a') Open, looks blocked (over half covered by something over 0.25 tiles high)", ""]
    for i, m in r['maps'].items():
        if m['open_looks_blocked']:
            L.append(f"- **{i}** ({len(m['open_looks_blocked'])}): " + ", ".join(f"{b['tile']} {b['covered']}" for b in m['open_looks_blocked']))
    L += ["", "## (b) Seams", ""]
    for s in r['seams']:
        bad = [x for x in s['rows'] if x['gap'] != 0 or x['step'] != 0 or x['a_ground'].split(' (')[1] != x['b_ground'].split(' (')[1]]
        L.append(f"### {s['a']} -> {s['b']} ({s['direction']}, offset {s['offset']}): {len(s['rows'])} tiles, {len(bad)} with a gap, a step or two sources")
        if bad:
            L.append("| A tile | B tile | Gap | Step | A ground | B ground |")
            L.append("|---|---|---|---|---|---|")
            L += [f"| {x['a_tile']} | {x['b_tile']} | {x['gap']} | {x['step']} | {x['a_ground']} | {x['b_ground']} |" for x in bad]
        L.append("")
    L += ["## (c) Doors against entry tiles", ""]
    for i, m in r['maps'].items():
        known = [d for d in m['doors'] if isinstance(d['door'], list)]
        unknown = [d for d in m['doors'] if not isinstance(d['door'], list)]
        if m['doors']:
            L.append(f"- **{i}**: " + "; ".join(f"{d['tile']} -> {d['to']}: door {d['door']}, {d['tiles_off']} tiles off" for d in known)
                     + (("; " if known else "") + f"{len(unknown)} door not known from the file" if unknown else ""))
    open(out, 'w', encoding='utf-8').write("\n".join(L) + "\n")


if __name__ == '__main__':
    sys.exit(main())
