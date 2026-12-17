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

Since the world fixes (BL-3101 to BL-3104, design WORLD-reads-as-it-plays) the report follows the game's own rules
for what it now draws, from the same code where it can (tools/letsgo/world_fit.py):
- (a) counts a fence fitted onto its run and a sign standing on its cell as showing their cell (line pieces), and
  the game's fillers (src/world_fill.rs, repeated here as `fillers`): undergrowth (the kit's small tree, measured from
  its own triangles where the game places it), the place's fence or its signpost, the kit's stone (a wall or window panel, a rock face),
  and nothing for a blocked cell of no kind, which `unclassified` lists by (tileset, metatile, count) (D-716);
- (b) measures each seam's gap with the ground the game draws for a model's holes, and its step on the cells open in
  both maps (the ones one walks across), with the base heights the game gives maps without a height map (S2a);
- (c) measures each drawn door's opening against its entry tile's face (WR-10: within a tenth of a tile);
- (d) ledges: for every ledge cell, whichever way it drops (east, west, south; read from its behaviour code), the drop
  across its jump edge and the lip: on a map whose ground has the heights, the real step in that ground; on a map
  dressed with the kit alone, the ledge cell's own ridge (D-360, world_fill.rs kit_ridge).

Since W2 (the kit maps), the same rules hold on every map dressed with kit pieces alone:
- a tree is a tree by the tileset its metatile number belongs to (a number above 639 is the map's second tileset's
  own: 0x2aa is a tree in Pallet Town's and not in Cerulean's), and a kit tree stands over its block's blocked tree
  cells (`centred`); the fillers fill what is still bare;
- (c) the kit's door table (`kit_doors`, world_fill.rs): every way into a building gets a door or an open doorway on
  the face of its entry tile the player crosses;
- (d) every south ledge's block carries a lip along its top.
"""
import argparse
import json
import math
import os
import struct
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'letsgo'))
import world_fit  # noqa: E402
import scenery_kinds  # noqa: E402
import wall_faces  # noqa: E402
import ledge_rule  # noqa: E402  (the importer's own ledge rule, import_letsgo_field.py imports the same module: ledges() asks it, the report keeps no rule of its own)

SUB = 4  # samples per tile side when measuring cover
HIGH = 0.25  # a drawn thing counts when more than this above the ground (tiles)
# world_fill.rs LEGACY_TREE_TILES: the old list, for a world.json made before the import named each map's trees.
LEGACY_TREE_TILES = {0x0e, 0x0f, 0x1c, 0x1d, 0x1e, 0x1f, 0x14, 0x15, 0x16, 0x17, 0x24, 0x25, 0x26, 0x27, 0x2aa, 0x2ab, 0x2b2, 0x2ba}


def is_tree(m, mid):
    """world_fill.rs is_tree: the import's tree metatiles (import_world.py tree_metatiles, from the tile data), or the
    old list for an older import."""
    ids = m.get('tree_metatiles')
    return mid in (LEGACY_TREE_TILES if ids is None else ids)


# world_fill.rs kit_doors: FireRed's arrow warps (MB_EAST/WEST/NORTH/SOUTH_ARROW_WARP) and its door (MB_WARP_DOOR,
# entered walking north), pokefirered include/constants/metatile_behaviors.h.
ARROWS = {0x62: (1, 0), 0x63: (-1, 0), 0x64: (0, -1), 0x65: (0, 1)}
MB_WARP_DOOR = 0x69


def way_in(m, x, z):
    """world_fill.rs way_in: the way the player walks into a warp's tile, or None."""
    w, h = len(m['tiles'][0]), len(m['tiles'])
    def tile(x, z):
        return m['tiles'][z][x] if 0 <= x < w and 0 <= z < h else '#'
    b = m['behaviors'][z * w + x]
    if b in ARROWS:
        return ARROWS[b]
    if b == MB_WARP_DOOR:
        return (0, -1)
    if tile(x, z) == 'X':
        # A blocked entry: walked into from its open side (south first, as a door is).
        return next(((-dx, -dz) for dx, dz in ((0, 1), (0, -1), (-1, 0), (1, 0)) if tile(x + dx, z + dz) not in 'XW#'), None)
    # An open entry against the building: walked in towards it (north first).
    return next(((dx, dz) for dx, dz in ((0, -1), (0, 1), (-1, 0), (1, 0)) if tile(x + dx, z + dz) == 'X'), None)


def mouth_ways(m):
    """world_fill.rs kit_cave_ways' mouths: (the cell the mouth is set in, the way one walks through it) for each way a map is walked out
    through: the blocked cell an arrow warp leads into, and a cave door's own cell."""
    w = len(m['tiles'][0])
    out = []
    for wp in m.get('warps', []):
        x, z = wp['at']
        b = m['behaviors'][z * w + x] if m.get('behaviors') else 0
        if b in ARROWS:
            out.append(((x + ARROWS[b][0], z + ARROWS[b][1]), ARROWS[b]))
        elif b == wall_faces.MB_CAVE_DOOR and way_in(m, x, z) is not None:
            out.append(((x, z), way_in(m, x, z)))
    return out


def mouth_cells(m):
    """world_fill.rs mouth_cells: the cells a map's ways are walked out through, where the kit and Let's Go set a cave mouth (kit_cave_ways):
    the blocked cell an arrow warp leads into, and a cave door's own cell."""
    return {c for c, _ in mouth_ways(m)}


def filler_boxes(m, boxes):
    """world_fill.rs filler_boxes: the boxes a bush filler keeps clear of: every building's, but in a cave a box holding a mouth cell is a cave
    mouth's, and the filler keeps clear of each such mouth cell's square instead (outdoors it is a building's: a gatehouse's), and of the
    square of each cell one walks on in front of the rock either side of it (`jamb_fronts`)."""
    if m.get('map_type') != 'MAP_TYPE_UNDERGROUND':
        return list(boxes)
    ways = mouth_ways(m)
    mouths = {c for c, _ in ways}
    holds = lambda b, c: b[0] <= c[0] <= b[1] and b[2] <= c[1] <= b[3]
    out = [b for b in boxes if not any(holds(b, c) for c in mouths)]
    square = lambda c: [c[0] - 0.5, c[0] + 0.5, c[1] - 0.5, c[1] + 0.5]
    held = sorted({(c, s) for c, s in ways if any(holds(b, c) for b in boxes)})
    out += [square(c) for c in sorted({c for c, _ in held})]
    out += [square(f) for f in sorted({f for c, s in held for f in jamb_fronts(m, c, s)})]
    return out


def jamb_fronts(m, c, step):
    """world_fill.rs jamb_fronts: the cells one walks on in front of the rock either side of the mouth `c` walked through `step` (the jambs):
    the cell before each blocked jamb, on the side one comes from."""
    w, h = len(m['tiles'][0]), len(m['tiles'])
    tile = lambda x, z: m['tiles'][z][x] if 0 <= x < w and 0 <= z < h else '#'
    out = []
    for s in (1, -1):
        jx, jz = c[0] + step[1] * s, c[1] + step[0] * s
        fx, fz = jx - step[0], jz - step[1]
        if tile(jx, jz) == 'X' and tile(fx, fz) not in 'XW#':
            out.append((fx, fz))
    return out


def kit_doors(m, maps):
    """world_fill.rs kit_doors, the door table of a map dressed with kit pieces (WR-10 to WR-12, WR-17): one row per
    doorway into a building not under a house or lab prop. Warps to the same place (map and arrival tile) within one
    tile of each other, diagonals counted, link by link, are one doorway; it is drawn on the face crossed walking into
    its first member one can enter from (open ground or FireRed's door), spanning the members beside it walked into
    the same way; a blocked member one only arrives on gets no door. Row: `tile` (that first member), `into`, `face`
    (the middle of the drawn face), `door`, `span` (the tiles the door spans), `members` (every warp of the doorway)."""
    w, h = len(m['tiles'][0]), len(m['tiles'])
    props = [p for p in m.get('props', []) if p.get('kind') in ('house', 'lab')]
    def tile(x, z):
        return m['tiles'][z][x] if 0 <= x < w and 0 <= z < h else '#'
    warps = [wp for wp in m['warps'] if maps.get(wp['map'], {}).get('indoor') and not any(
        p['at'][0] <= wp['at'][0] < p['at'][0] + p['size'][0] and p['at'][1] <= wp['at'][1] < p['at'][1] + p['size'][1] for p in props)]
    done, out = set(), []
    for i in range(len(warps)):
        if i in done:
            continue
        group, k = [i], 0
        done.add(i)
        while k < len(group):
            a = warps[group[k]]
            for j, b in enumerate(warps):
                if j not in done and b['map'] == a['map'] and b['to'] == a['to'] and abs(a['at'][0] - b['at'][0]) <= 1 and abs(a['at'][1] - b['at'][1]) <= 1:
                    done.add(j)
                    group.append(j)
            k += 1
        members = [list(warps[j]['at']) for j in sorted(group)]
        def enters(c):
            return tile(*c) != 'X' or m['behaviors'][c[1] * w + c[0]] == MB_WARP_DOOR
        left = [c for c in members if enters(c)] if len(members) > 1 and any(enters(c) for c in members) else list(members)
        while left:
            first = left.pop(0)
            into = way_in(m, *first)
            if into is None:
                continue
            side = (abs(into[1]), abs(into[0]))
            span = [first]
            while True:
                nxt = next((c for c in left if way_in(m, *c) == into and any(
                    (s[0] + side[0], s[1] + side[1]) == tuple(c) or (s[0] - side[0], s[1] - side[1]) == tuple(c) for s in span)), None)
                if nxt is None:
                    break
                left.remove(nxt)
                span.append(nxt)
            span.sort()
            n = len(span)
            face = [sum(c[0] for c in span) / n - into[0] / 2, sum(c[1] for c in span) / n - into[1] / 2]
            out.append(dict(tile=first, to=warps[group[0]]['map'], into=list(into), face=face, span=span, members=members,
                            door=m['behaviors'][first[1] * w + first[0]] == MB_WARP_DOOR))
    return out


def porch_walls(m, doors):
    """world_fill.rs porch_walls (WR-16): [(entry tile, side)] for each side face of an open tile a door row spans that
    has no blocked cell beside it and whose neighbour is not the same doorway (its span or its other warps)."""
    w, h = len(m['tiles'][0]), len(m['tiles'])
    def tile(x, z):
        return m['tiles'][z][x] if 0 <= x < w and 0 <= z < h else 'X'
    out = []
    for d in doors:
        ix, iz = d['into']
        for x, z in d['span']:
            if tile(x, z) == 'X':
                continue
            for sx, sz in ((iz, ix), (-iz, -ix)):
                n = [x + sx, z + sz]
                doorway = n in d['members'] or any(e['into'] == d['into'] and n in e['span'] for e in doors)
                if tile(*n) != 'X' and not doorway:
                    out.append(((x, z), (sx, sz)))
    return out


def free_faces(m, doors, walls):
    """WR-16's measure: side faces of open tiles a door row spans with nothing blocking beside them, not the same
    doorway and no wall."""
    w, h = len(m['tiles'][0]), len(m['tiles'])
    def tile(x, z):
        return m['tiles'][z][x] if 0 <= x < w and 0 <= z < h else 'X'
    out = []
    for d in doors:
        ix, iz = d['into']
        for x, z in d['span']:
            if tile(x, z) == 'X':
                continue
            for sx, sz in ((iz, ix), (-iz, -ix)):
                n = [x + sx, z + sz]
                doorway = n in d['members'] or any(e['into'] == d['into'] and n in e['span'] for e in doors)
                if tile(*n) != 'X' and not doorway and ((x, z), (sx, sz)) not in walls:
                    out.append(dict(tile=[x, z], side=[sx, sz]))
    return out


RELEASED =['pallet', 'route1', 'viridian', 'route2', 'route22', 'viridian_forest', 'pewter', 'route3', 'mt_moon_1f']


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
        self.holes = [[ch == '1' for ch in row] for row in d.get('holes', [])]
        self.edge_tints = d.get('edge_tints', {})

    def sample(self, x, z):
        """Bilinear, as the game reads it (models.rs Heights::at)."""
        return world_fit_sample(self.res, self.grid, x, z) if self.cols else 0.0

    def at(self, x, z):
        if not self.cols:
            return 0.0
        r = min(max(int(round((z + 0.5) * self.res)), 0), self.rows - 1)
        c = min(max(int(round((x + 0.5) * self.res)), 0), self.cols - 1)
        return float(self.grid[r][c])


def world_fit_sample(res, grid, x, z):
    H, W = len(grid), len(grid[0])
    gx = min(max((x + 0.5) * res - 0.5, 0), W - 1)
    gz = min(max((z + 0.5) * res - 0.5, 0), H - 1)
    x0, z0 = int(gx), int(gz)
    x1, z1 = min(x0 + 1, W - 1), min(z0 + 1, H - 1)
    fx, fz = gx - x0, gz - z0
    return (grid[z0][x0] * (1 - fx) + grid[z0][x1] * fx) * (1 - fz) + (grid[z1][x0] * (1 - fx) + grid[z1][x1] * fx) * fz


class Flat:
    """A map without a height map stands at its base height (S2a, models.rs spread_bases)."""
    def __init__(self, base):
        self.base, self.trees, self.holes, self.edge_tints, self.cols = base, [], [], {}, 0

    def at(self, x, z):
        return self.base

    def sample(self, x, z):
        return self.base


def spread_bases(maps, heights_of):
    """models.rs spread_bases: each map with a height map gives the maps beside it the mean height of the edge they
    meet over the cells open in both (the whole edge when none is); a map without one passes its base on."""
    out, queue = {}, []
    for i, h in heights_of.items():
        if h is None:
            continue
        m = maps[i]
        for c in m['connections']:
            j = c['map']
            if j in heights_of or j in out or j not in maps or maps[j]['indoor']:
                continue
            edge = world_fit.shared_edge(m, maps[j], c)
            cells = [a for a, _, both in edge if both] or [a for a, _, _ in edge]
            pts = [world_fit.edge_point(m, a, c['direction']) for a in cells]
            # Just inside the edge, as the game reads it (0.49 from the cell's centre).
            pts = [(x + (0.01 if c['direction'] == 'left' else -0.01 if c['direction'] == 'right' else 0),
                    z + (0.01 if c['direction'] == 'up' else -0.01 if c['direction'] == 'down' else 0)) for x, z in pts]
            out[j] = sum(h.sample(x, z) for x, z in pts) / max(len(pts), 1)
            queue.append(j)
    while queue:
        i = queue.pop(0)
        for c in maps[i]['connections']:
            j = c['map']
            if j in heights_of or j in out or j not in maps or maps[j]['indoor']:
                continue
            out[j] = out[i]
            queue.append(j)
    return out


# ---------------------------------------------------------------- fillers (src/world_fill.rs, the same rule)
def tree_spot(m, x, z, centred):
    """world_fill.rs tree_spot: where the kit tree of the block anchored at (x, z) stands, and the block's cells it
    stands over (all four; with `centred`, only the block's blocked tree cells), or None."""
    w, h = len(m['tiles'][0]), len(m['tiles'])
    props = [p for p in m.get('props', []) if p.get('kind') in ('house', 'lab', 'sign')]
    def meta(x, z):
        return m['cells'][z * w + x] & 0x3ff if 0 <= x < w and 0 <= z < h else -1
    if x % 2 or z % 2 or not is_tree(m, meta(x, z)) or any(
            p['at'][0] <= x < p['at'][0] + p['size'][0] and p['at'][1] <= z < p['at'][1] + p['size'][1] for p in props):
        return None
    # Only where a blocked cell draws a tree (world_fill.rs): an open cell never gets one.
    cells = [(cx, cz) for cx, cz in ((x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1))
             if cx < w and cz < h and m['tiles'][cz][cx] == 'X' and is_tree(m, meta(cx, cz))]
    if not cells:
        return None
    if not centred:
        return (x + 0.5, z + 0.5), [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)]
    return (sum(c[0] for c in cells) / len(cells), sum(c[1] for c in cells) / len(cells)), cells


def kit_covers(m, x, z, lg_trees, centred=False):
    """world_fill.rs kit_covers: the kit pieces placed from FireRed's cells cover a blocked cell."""
    w = len(m['tiles'][0])
    props = [p for p in m.get('props', []) if p.get('kind') in ('house', 'lab', 'sign')]
    def prop(x, z):
        return any(p['at'][0] <= x < p['at'][0] + p['size'][0] and p['at'][1] <= z < p['at'][1] + p['size'][1] for p in props)
    def meta(x, z):
        return m['cells'][z * w + x] & 0x3ff if 0 <= x < w and 0 <= z < len(m['tiles']) else -1
    if prop(x, z):
        return True
    if is_tree(m, meta(x, z)):
        spot = tree_spot(m, x - x % 2, z - z % 2, centred)
        return spot is not None and not any(math.hypot(a - spot[0][0], b - spot[0][1]) < 1.6 for a, b in lg_trees)
    return (x, z) not in path_out(m)


def path_out(m):
    """world_fill.rs path_out (BUG-c4a18854): the path a way out to the open is walked out along: from each arrow warp that leads to an outdoor
    map (a warp's `to_indoor`, set by main as World::load sets it), on a map that is no cave, the blocked cells straight on in the arrow's
    direction up to the map's edge or the first cell of a kind (a tree, fence, stone, round bush or signpost). Nothing stands on it."""
    if m.get('map_type') == 'MAP_TYPE_UNDERGROUND' or not any(wp.get('to_indoor') is False for wp in m.get('warps', [])):
        return set()
    w, h = len(m['tiles'][0]), len(m['tiles'])
    signs = {tuple(sg['at']) for sg in m.get('signs', [])}

    def of_a_kind(x, z):
        mid_ = m['cells'][z * w + x] & 0x3ff
        return (is_tree(m, mid_) or is_fence(m, mid_) or mid_ in set(m['stone_metatiles']) or mid_ in set(m['bush_metatiles'])
                or ((x, z) in signs and m['behaviors'][z * w + x] == 0x84))
    out = set()
    for wp in m.get('warps', []):
        x, z = wp['at']
        b = m['behaviors'][z * w + x] if m.get('behaviors') else 0
        if b not in ARROWS or wp.get('to_indoor') is not False:
            continue
        dx, dz = ARROWS[b]
        x, z = x + dx, z + dz
        while 0 <= x < w and 0 <= z < h and m['tiles'][z][x] == 'X' and not of_a_kind(x, z):
            out.add((x, z))
            x, z = x + dx, z + dz
    return out


FACE_RULE = True    # D-703 (was D-260): every blocked tree cell gets its undergrowth (world_fill.rs fillers); off to measure the game before it


def fillers(m, cover, kit_pass, lg_trees, centred=False, kinds=3, kindless=None):
    """world_fill.rs fillers: [(x, z, kind)] for blocked cells nothing drawn shows (D-703: and every blocked tree cell under a kit tree
    outside a house, lab or sign prop). A blocked cell of no kind gets nothing; it is appended to `kindless` as (x, z, metatile)."""
    w, h = len(m['tiles'][0]), len(m['tiles'])
    signs = {tuple(sg['at']) for sg in m.get('signs', [])} | {tuple(p['at']) for p in m.get('props', []) if p.get('kind') == 'sign'}
    props = [p for p in m.get('props', []) if p.get('kind') in ('house', 'lab', 'sign')]
    def fence(x, z):
        return 0 <= x < w and 0 <= z < h and m['tiles'][z][x] == 'X' and is_fence(m, m['cells'][z * w + x] & 0x3ff)
    out = []
    mouths = mouth_cells(m)
    for z in range(h):
        for x in range(w):
            if m['tiles'][z][x] != 'X':
                continue
            if (x, z) in mouths:
                continue        # an exit's opening, where the cave mouth stands: no filler (look|any|filler-stands-in-exit-openings)
            if kit_pass and kit_covers(m, x, z, lg_trees, centred):
                on_prop = any(p['at'][0] <= x < p['at'][0] + p['size'][0] and p['at'][1] <= z < p['at'][1] + p['size'][1] for p in props)
                if not (FACE_RULE and is_tree(m, m['cells'][z * w + x] & 0x3ff) and not on_prop):
                    continue
            if cover(x, z) >= 0.5:
                continue
            mid_ = m['cells'][z * w + x] & 0x3ff
            # world_fill.rs fillers, in its order (D-716): a signpost is a signboard, then a fence, a cave's rock (its undergrowth), stone,
            # bush; a cell of no kind gets nothing and is listed.
            if (x, z) in signs or m['behaviors'][z * w + x] == 0x84:
                kind = 'sign'
            elif fence(x, z):
                kind = 'fence'
            elif m['map_type'] == 'MAP_TYPE_UNDERGROUND':
                kind = 'bush'
            elif mid_ in set(m['stone_metatiles']):
                kind = 'stone'
            elif mid_ in set(m['bush_metatiles']):
                kind = 'round_bush'
            elif is_tree(m, mid_):
                kind = 'bush'
            else:
                if kindless is not None:
                    kindless.append((x, z, mid_))
                continue
            out.append((x, z, kind))
    return out


def is_fence(m, mid):
    """world_fill.rs is_fence: the general tileset's fence pieces or one of the map's `fence_metatiles` (D-716)."""
    return mid in world_fit.FENCES or mid in set(m['fence_metatiles'])


_bush = {}


BUSH_REACH = 0.56  # world_fill.rs
SPILL = 0.22  # world_fill.rs
BUSH_SCALE = 0.48  # world_fill.rs
CAVE_BUSH_SCALE = 0.6  # world_fill.rs: a cave keeps its released look
CAVE_BUSH_REACH = 0.7
CAVE_SHIFT = 0.45


def box_gap(x, z, b):
    return max(max(b[0] - x, x - b[1], 0.0), max(b[2] - z, z - b[3], 0.0))


def open_side(m, c):
    """world_fill.rs open_side: a cell one walks on (not blocked), or one off the map."""
    x, z = c
    return x < 0 or z < 0 or z >= len(m['tiles']) or x >= len(m['tiles'][0]) or m['tiles'][z][x] != 'X'


def bush_spot(cell, boxes, cave=False, opened=lambda c: True):
    """world_fill.rs bush_spot: where a bush filler stands and its size, clear of every building box; its crown spills past
    its cell at most SPILL into a cell one walks on (`opened`)."""
    x, z = float(cell[0]), float(cell[1])
    reach, shift, spill = (CAVE_BUSH_REACH, CAVE_SHIFT, 1e9) if cave else (BUSH_REACH, 0.3, SPILL)
    for b in boxes:
        x0, x1, z0, z1 = b[:4]     # a building box's footprint (world_fit.building_boxes adds its top)
        over_z = z0 - reach < z < z1 + reach
        over_x = x0 - reach < x < x1 + reach
        if over_z and x < x0 and x0 - x < reach:
            x = max(x0 - reach, cell[0] - shift)
        elif over_z and x > x1 and x - x1 < reach:
            x = min(x1 + reach, cell[0] + shift)
        elif over_x and z < z0 and z0 - z < reach:
            z = max(z0 - reach, cell[1] - shift)
        elif over_x and z > z1 and z - z1 < reach:
            z = min(z1 + reach, cell[1] + shift)
    gap = min([box_gap(x, z, b) for b in boxes] or [1e9])

    def room(off, side):
        return 1e9 if off == 0 or not opened(side) else (0.5 + spill - abs(off)) / reach
    dx, dz = x - cell[0], z - cell[1]
    sign = lambda v: (v > 0) - (v < 0)
    return x, z, min(max(gap / reach, 0.3), 1.0, room(dx, (cell[0] + sign(dx), cell[1])), room(dz, (cell[0], cell[1] + sign(dz))))


def piece_samples(assets, name, px, pz, scale, yaw, low=False, yscale=None):
    """The samples a kit piece (letsgo/kit/<name>.glb) covers where the game places it (presentation.rs piece(): turned
    by `yaw` about +y, scaled by `scale`, its foot on the ground): triangles more than HIGH above that ground; with `low`,
    only what lies between HIGH and head height (world_fit.low_samples: what one would walk into)."""
    path = os.path.join(assets, 'letsgo', 'kit', name + '.glb')
    if path not in _bush:
        _bush[path] = [t for _, t in glb_triangles(path)] if os.path.exists(path) else []
    cy, sy = math.cos(yaw), math.sin(yaw)
    out = set()
    ys = scale if yscale is None else yscale
    for tri in _bush[path]:
        if max(v[1] for v in tri) * ys <= HIGH:
            continue
        # Bevy's rotation about +y: x' = x cos + z sin, z' = -x sin + z cos.
        if low:
            out |= world_fit.low_samples([(px + (vx * cy + vz * sy) * scale, vy * ys, pz + (-vx * sy + vz * cy) * scale) for vx, vy, vz in tri], 0.0)
            continue
        moved = [(px + (vx * cy + vz * sy) * scale, 0.0, pz + (-vx * sy + vz * cy) * scale) for vx, _, vz in tri]
        out |= tri_samples(moved)
    return out


def bush_samples(assets, x, z, ground, size=1.0, place=None, low=False, cave=False):
    """The samples the undergrowth filler covers where the game places it (presentation.rs spawn_fillers and piece():
    the kit's small tree at 0.6 with the same yaw and size jitter), more than HIGH above its ground."""
    seed = abs(x * 29 + z * 13)
    px, pz = place if place else (x, z)
    jitter = 0.92 + (seed % 5) * 0.04
    return piece_samples(assets, 'tree3', px, pz, (CAVE_BUSH_SCALE if cave else BUSH_SCALE) * size * jitter, (seed % 12) * 0.52, low)


def kit_tree_samples(assets, ax, az, px, pz, low=False):
    """world_fill.rs kit_tree and presentation.rs spawn_map_blocks: the kit tree of the block anchored at (ax, az), standing
    at (px, pz): its kind mixed by cell, at 0.8 with the piece's jitter."""
    kinds = ['tree'] + [n for n in ('tree2', 'tree3') if os.path.exists(os.path.join(assets, 'letsgo', 'kit', n + '.glb'))]
    seed = abs(ax * 31 + az * 17)
    kind = (seed // 7 + abs(ax // 2 * 3 + az // 2)) % len(kinds)
    return piece_samples(assets, kinds[kind], px, pz, 0.8 * (0.92 + (seed % 5) * 0.04), (seed % 12) * 0.52, low)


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


def kit_cover(m, lg_trees=(), centred=False, assets=None, low=False):
    """Samples covered by what the game draws on a kit (or overlay) map from FireRed's cells (see the module text)."""
    w = len(m['tiles'][0]); samples = set()
    props = [p for p in m.get('props', []) if p.get('kind') in ('house', 'lab', 'sign')]
    def covered_by_prop(x, z):
        return any(p['at'][0] <= x < p['at'][0] + p['size'][0] and p['at'][1] <= z < p['at'][1] + p['size'][1] for p in props)
    for p in props:
        if not low:     # a house's footprint is a building (its door tile is a way in, not a wall one walks through)
            samples |= rect_samples(p['at'][0] - 0.5, p['at'][1] - 0.5, p['at'][0] + p['size'][0] - 0.5, p['at'][1] + p['size'][1] - 0.5)
    for z, row in enumerate(m['tiles']):
        for x, ch in enumerate(row):
            mid = m['cells'][z * w + x] & 0x3ff
            if is_tree(m, mid) and not covered_by_prop(x, z):
                spot = tree_spot(m, x, z, centred)
                if spot is not None and not any(math.hypot(a - spot[0][0], b - spot[0][1]) < 1.6 for a, b in lg_trees):
                    if assets and os.path.exists(os.path.join(assets, 'letsgo', 'kit', 'tree.glb')):
                        samples |= kit_tree_samples(assets, x, z, spot[0][0], spot[0][1], low)    # D-260: the tree as drawn, not the cells it stands over
                        continue
                    if low:
                        continue
                    for cx, cz in spot[1]:
                        samples |= rect_samples(cx - 0.5, cz - 0.5, cx + 0.5, cz + 0.5)
            elif ch == 'X' and not covered_by_prop(x, z):
                samples |= rect_samples(x - 0.49, z - 0.49, x + 0.49, z + 0.49)
    return samples


def area_cover(tris, heights, overhead=False):
    """Samples covered by the area's triangles standing more than HIGH above the ground; never tall grass or flowers
    (world_fit.WALK_THROUGH); with `overhead`, not the parts wholly above world_fit.OVERHEAD either (for open cells)."""
    samples = set()
    for path, tri in tris:
        if world_fit.walk_through(path) or 'fence' in path.lower():
            continue        # a fence is fitted onto FireRed's run by the game: line_pieces counts it where it stands
        top = max(v[1] for v in tri)
        cx, cz = sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3
        ground = heights.at(cx, cz) if heights else 0.0
        if top - ground > HIGH and not (overhead and min(v[1] for v in tri) - ground > world_fit.OVERHEAD):
            samples |= tri_samples(tri)
    return samples


DOOR_BEHAVIOURS = (96, 98, 99, 101)     # a door or warp cell a building's face covers is not a fault


def blocked_lists(m, samples, open_samples=None):
    """(a) and (a'): `open_samples` (default `samples`) is what counts against an open cell."""
    w = len(m['tiles'][0]); share = share_by_tile(samples)
    open_share = share if open_samples is None else share_by_tile(open_samples)
    blocked, looks = [], []
    for z, row in enumerate(m['tiles']):
        for x, ch in enumerate(row):
            s = round(share.get((x, z), 0.0), 2)
            if ch == 'X' and s < 0.5 and not wall_faces.exit_cell(m, x, z):     # a warp's way out shows open (BUG-fba48c15)
                blocked.append(dict(tile=[x, z], covered=s, metatile=m['cells'][z * w + x] & 0x3ff,
                                    behaviour=m['behaviors'][z * w + x], collision=(m['cells'][z * w + x] >> 10) & 3))
            elif ch in '.pg' and round(open_share.get((x, z), 0.0), 2) > 0.5 and m['behaviors'][z * w + x] not in DOOR_BEHAVIOURS:
                looks.append(dict(tile=[x, z], covered=round(open_share.get((x, z), 0.0), 2), behaviour=m['behaviors'][z * w + x]))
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


# ---------------------------------------------------------------- the census (design VERMILION-harbour-fix, "The census as a standing check")
CENSUS_SUB = 8        # samples per cell side
THING_HIGH = 0.35     # a standing thing counts as the top surface when it rises more than this above the ground
CENSUS_CLASSES = 'ADEF'


def _census_samples(tri, sub):
    """(sample, y) for every sample of `sub` per cell side whose centre falls inside the triangle's footprint."""
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = tri
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-9:
        return
    for sx in range(math.floor((min(ax, bx, cx) + 0.5) * sub), math.ceil((max(ax, bx, cx) + 0.5) * sub) + 1):
        for sz in range(math.floor((min(az, bz, cz) + 0.5) * sub), math.ceil((max(az, bz, cz) + 0.5) * sub) + 1):
            px, pz = (sx + 0.5) / sub - 0.5, (sz + 0.5) / sub - 0.5
            l1 = ((bz - cz) * (px - cx) + (cx - bx) * (pz - cz)) / d
            l2 = ((cz - az) * (px - cx) + (ax - cx) * (pz - cz)) / d
            if l1 >= 0 and l2 >= 0 and l1 + l2 <= 1:
                yield (sx, sz), l1 * ay + l2 * by + (1 - l1 - l2) * cy


def census(m, mats, heights=None, sub=CENSUS_SUB):
    """The top-down census of one outdoor map drawn from a Let's Go area, per FireRed cell (8 x 8 samples each):
    A walkable, water is the top surface; D FireRed water drawn as land (ground, planks, pier, ship: a walk surface or a thing on top);
    E FireRed water under two or more water surfaces; F walkable with no Let's Go surface at all (the game lays its fall-back green ground).
    `mats` is [(scene, node path, material, triangle)]. Returns {class: [{first: [x, z], cells: n, tiles: [[x, z], ...]}]}: one group per
    set of touching cells of a class (4-neighbours)."""
    top = {}
    layers = {}
    for scene, path, material, tri in mats:
        k = scenery_kinds.kind(material)
        if k == 'water':
            kind = 'water'
        elif k in ('ground', 'paving', 'bridge', 'rock'):
            kind = 'ground'
        elif k in scenery_kinds.STANDING:
            kind = 'thing'
        else:
            continue
        for smp, y in _census_samples(tri, sub):
            if kind == 'thing':
                ground = heights.at((smp[0] + 0.5) / sub - 0.5, (smp[1] + 0.5) / sub - 0.5) if heights else 0.0
                if y - ground <= THING_HIGH:
                    continue
            if kind == 'water':
                layers.setdefault(smp, set()).add((scene, path, round(y, 1)))
            if smp not in top or y > top[smp][0]:
                top[smp] = (y, kind)
    h, w = len(m['tiles']), len(m['tiles'][0])
    cls = {c: set() for c in CENSUS_CLASSES}
    n = sub * sub
    for z in range(h):
        for x in range(w):
            ch = m['tiles'][z][x]
            walk = ch not in 'XW'
            water_top = ground_top = thing_top = none = two = 0
            for sx in range(x * sub, (x + 1) * sub):
                for sz in range(z * sub, (z + 1) * sub):
                    t = top.get((sx, sz))
                    if t is None:
                        none += 1
                    elif t[1] == 'water':
                        water_top += 1
                    elif t[1] == 'ground':
                        ground_top += 1
                    else:
                        thing_top += 1
                    if len(layers.get((sx, sz), ())) >= 2:
                        two += 1
            if walk and water_top * 2 > n:
                cls['A'].add((x, z))
            if ch == 'W' and (ground_top + thing_top) * 2 > n:
                cls['D'].add((x, z))
            if ch == 'W' and two * 2 > n:
                cls['E'].add((x, z))
            if walk and none * 2 > n:
                cls['F'].add((x, z))
    out = {}
    for c, cells in cls.items():
        groups, left = [], set(cells)
        while left:
            start = min(left, key=lambda t: (t[1], t[0]))
            part, stack = [], [start]
            left.discard(start)
            while stack:
                t = stack.pop()
                part.append(t)
                for d in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    nb = (t[0] + d[0], t[1] + d[1])
                    if nb in left:
                        left.discard(nb)
                        stack.append(nb)
            part.sort(key=lambda t: (t[1], t[0]))
            groups.append(dict(first=list(part[0]), cells=len(part), tiles=[list(t) for t in part]))
        groups.sort(key=lambda g: (g['first'][1], g['first'][0]))
        out[c] = groups
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument('--world', required=True)
    ap.add_argument('--assets', required=True, help='the output/assets folder that holds letsgo/scenery.json')
    ap.add_argument('--out', required=True)
    ap.add_argument('--json')
    ap.add_argument('--without-face-rule', action='store_true', help='measure as the game was before D-260: no filler for a kit tree that leaves a side bare')
    ap.add_argument('--maps', help='only these maps (comma separated); no seams are measured then')
    a = ap.parse_args(argv)
    global FACE_RULE
    FACE_RULE = not a.without_face_rule
    old = scenery_kinds.older_import(os.path.join(a.assets, 'letsgo'))
    if old:
        raise SystemExit(old)
    world = json.load(open(a.world, encoding='utf-8'))
    scenery = json.load(open(os.path.join(a.assets, 'letsgo', 'scenery.json'), encoding='utf-8'))
    maps = {m['id']: m for m in world['maps']}
    for m in world['maps']:
        for wp in m.get('warps', []):
            wp['to_indoor'] = maps[wp['map']]['indoor'] if wp['map'] in maps else None      # as World::load sets Warp::to_indoor
    outdoor = [m['id'] for m in world['maps'] if not m['indoor']]
    order = [i for i in RELEASED if i in outdoor] + [i for i in outdoor if i not in RELEASED]
    if a.maps:
        order = [i for i in order if i in a.maps.split(',')]
    lg = [i for i in order if i in scenery]
    report = dict(letsgo_areas=lg, kit_maps=[i for i in order if i not in scenery], maps={})
    # A map's triangles are read when it is measured and let go after it (pc-memory-spikes-1207: every map's were held to the end, for
    # the seams, which take only the gaps at their edge cells: those are measured while the map's triangles are read).
    heights_of, gaps = {}, {}
    for i in lg:
        heights_of[i] = Heights(json.load(open(os.path.join(a.assets, scenery[i]['heights']), encoding='utf-8'))) if scenery[i].get('heights') else None
    bases = spread_bases(maps, {i: h for i, h in heights_of.items() if h is not None}) if not a.maps else {}
    for i in order:
        if heights_of.get(i) is None:
            heights_of[i] = Flat(bases.get(i, 0.0))
    plan = seam_plan([] if a.maps else order, maps)
    asked = seam_queries(plan, maps)
    for i in order:
        m = maps[i]
        tris_of, boxes_of, body_of, mats_of = {}, {}, {}, {}
        if i in lg:
            per_scene = [world_fit.glb_triangles(os.path.join(a.assets, s['path']), materials=True) for s in scenery[i]['scenes']]
            mats = [t for scene in per_scene for t in scene]
            mats_of[i] = [(si, t[0], t[1], t[2]) for si, scene in enumerate(per_scene) for t in scene]
            tris_of[i] = [(p, t) for p, _, t in mats]
            # The importer's heights['buildings'] (what the game's bush_spot keeps clear of) holds every building box, a cave mouth's too;
            # the cells a building covers are its body's only (CM-1: a cave mouth is no building's body), as the importer reads them.
            boxes_of[i] = world_fit.building_boxes(mats)
            body_of[i] = world_fit.body_boxes(list(zip(scenery[i]['scenes'], per_scene)))
            del per_scene, mats
        gaps.update(edge_gaps(m, asked.get(i, ()), tris_of, scenery, heights_of.get(i)))
        trees = heights_of[i].trees if i in lg else ()
        # SF-6: an import that fills the bare blocking cells with the area's own things (the map's fills scene) leaves the
        # kit nothing to stand there: no kit tree, stone or filler (presentation.rs).
        hfile = scenery[i].get('heights') if i in lg else None
        fills = bool(hfile) and any(f.get('drawn') for f in json.load(open(os.path.join(a.assets, hfile), encoding='utf-8')).get('fill', []))
        kit_pass = i not in lg or (bool(scenery[i].get('overlay')) and not fills)
        centred = kit_pass  # a map dressed with kit pieces (on Let's Go's ground since W1, on the kit's own since W2)
        samples = kit_cover(m, trees, centred, a.assets) if kit_pass else set()
        kit_samples, pieces = set(samples), set()
        # D-260 (b): what stands between HIGH and head height over a cell one walks on is a wall one walks through.
        low = kit_cover(m, trees, centred, a.assets, low=True) if kit_pass else set()
        if i in lg:
            for p_, t_ in tris_of[i]:
                if not world_fit.walk_through(p_):
                    low |= world_fit.low_samples(t_, heights_of[i].at(sum(v[0] for v in t_) / 3, sum(v[2] for v in t_) / 3))
        open_samples = set(samples)
        filled = []
        unclassified = {}
        if i in lg:
            area = area_cover(tris_of[i], heights_of[i])
            open_samples |= area_cover(tris_of[i], heights_of[i], overhead=True)
            lines = world_fit.line_pieces(m, tris_of[i]) | world_fit.building_cells(m, body_of[i])
            for x, z in lines:
                area |= rect_samples(x - 0.5, z - 0.5, x + 0.5, z + 0.5)
            share = share_by_tile(area)
            samples |= area
        else:
            share = {}
        # The game's fillers (world_fill.rs), on every outdoor map: one drawn from a Let's Go area, and (W2) one
        # dressed with the kit alone.
        bxs = boxes_of.get(i) or [[p['at'][0] - 0.5, p['at'][0] + p['size'][0] - 0.5, p['at'][1] - 0.5, p['at'][1] + p['size'][1] - 0.5]
                                  for p in m.get('props', []) if p.get('kind') in ('house', 'lab')]
        # D-260: the cells the import lists in <map>_walls.json have a side nothing shows; the game stands its filler on them.
        wfile = os.path.join(a.assets, 'letsgo', wall_faces.walls_name(i))
        walls = {tuple(c) for c in json.load(open(wfile, encoding='utf-8'))['cells']} if i in lg and os.path.exists(wfile) else set()
        kindless = []
        for x, z, kind in fillers(m, lambda x, z: 0.0 if (x, z) in walls else share.get((x, z), 0.0), kit_pass, trees, centred, kindless=kindless):
            if kind in ('bush', 'round_bush'):
                cave = m['map_type'] == 'MAP_TYPE_UNDERGROUND'
                # world_fill.rs Filler::RoundBush: FireRed's round bush stands on its own cell at full size, never shoved (lead 12-08).
                bx, bz, size = bush_spot((x, z), filler_boxes(m, bxs), cave, lambda c, m=m: open_side(m, c)) if kind == 'bush' else (x, z, 1.0)
                filled.append(dict(tile=[x, z], kind=kind, at=[round(bx, 3), round(bz, 3)], size=round(size, 3), reach=CAVE_BUSH_REACH if cave else BUSH_REACH))
                piece = bush_samples(a.assets, x, z, heights_of[i].at(bx, bz), size, (bx, bz), cave=cave)
                low |= bush_samples(a.assets, x, z, heights_of[i].at(bx, bz), size, (bx, bz), low=True, cave=cave)
            else:
                filled.append(dict(tile=[x, z], kind=kind))
                piece = rect_samples(x - 0.5, z - 0.5, x + 0.5, z + 0.5)
            samples |= piece
            open_samples |= piece
            pieces |= piece
        for _, _, mid_ in kindless:
            unclassified[mid_] = unclassified.get(mid_, 0) + 1
        blocked, looks = blocked_lists(m, samples, open_samples)
        # D-260: the blocked cells with a side one meets them from that nothing drawn covers (wall_faces.py): invisible walls.
        face_samples = samples
        if i in lg:
            # The importer's own measure of what the area draws (wall_faces.map_samples: the same function that wrote <map>_walls.json),
            # with the kit pieces and the fillers the game adds.
            import import_letsgo_field, area_rules
            fm = area_rules.with_closed_ledges_as_wall(m)[0] if scenery[i].get('cave') else m
            hj = heights_of[i]
            face_samples = wall_faces.map_samples(os.path.join(a.assets, 'letsgo'), scenery[i], fm, lambda x, z, hj=hj: hj.sample(x, z),
                                                  import_letsgo_field.bridge_cover) | kit_samples | pieces
        faces = [dict(tile=[x, z], side=[dx, dz], covered=round(c, 2)) for x, z, dx, dz, c in wall_faces.sides(fm if i in lg else m, face_samples) if c < wall_faces.FACE_SHOWN]
        door_cells = {tuple(c) for e in world_fit.entries(m, maps) for c in e['cells']}
        held = share_by_tile(low)
        through = [dict(tile=[x, z], covered=round(held[(x, z)], 2)) for (x, z) in sorted(held) if 0 <= z < len(m['tiles']) and 0 <= x < len(m['tiles'][0])
                   and m['tiles'][z][x] not in 'XW' and (x, z) not in door_cells and held[(x, z)] >= 0.5]
        for b in blocked:
            b['nearest_drawn'] = nearest_drawn(b['tile'], samples)
        found = world_fit.doors([dict(path=p, verts=t) for p, t in tris_of[i] if scenery_kinds.is_door_node(p)]) if i in lg else []
        # The kit's door table (world_fill.rs kit_doors), on a map dressed with kit pieces whose area draws no door.
        rows = kit_doors(m, maps) if kit_pass and not found else []
        walls = porch_walls(m, rows)
        entries = []
        for wp in m['warps']:
            if maps.get(wp['map'], {}).get('indoor'):
                e = dict(tile=wp['at'], to=wp['map'])
                row = next((d for d in rows if list(wp['at']) in d['span']), None)
                arrival = next((d for d in rows if list(wp['at']) in d['members']), None)
                if row:
                    # The door is drawn across the span's faces; this tile's part is its own edge on the side it is
                    # walked into from, coming from the tile before it (which must be open ground). Off: how far this
                    # tile's part lies off the drawn face's line, or past its ends.
                    opening = {(0, -1): 'down', (0, 1): 'up', (1, 0): 'left', (-1, 0): 'right'}[tuple(row['into'])]
                    tx, tz = world_fit.tile_face(tuple(wp['at']), opening)
                    ix, iz = row['into']
                    across = abs((tx - row['face'][0]) * ix + (tz - row['face'][1]) * iz)
                    along = abs((tx - row['face'][0]) * iz + (tz - row['face'][1]) * ix)
                    ax, az = wp['at'][0] - ix, wp['at'][1] - iz
                    w = len(m['tiles'][0])
                    e.update(door=row['face'], opening=opening, face=[tx, tz], kit=True, kind='door' if row['door'] else 'opening',
                             span=len(row['span']), tiles_off=round(across + max(0.0, along - (len(row['span']) - 1) / 2), 2),
                             approach_open=0 <= ax < w and 0 <= az < len(m['tiles']) and m['tiles'][az][ax] not in 'XW')
                elif arrival:
                    # WR-17: a tile one only arrives on, coming out of its doorway's building; drawn with that doorway.
                    e.update(door=arrival['face'], kit=True, kind='arrival', doorway=arrival['span'], tiles_off=0.0, approach_open=True)
                elif found:
                    # SF-4: the door stands on its entry, the warp cells side by side into one map being one entry.
                    # (the face the importer sets the door on: an arrow warp's is the side its arrow points to, world_fit.entry_face)
                    at = next((e_ for e_ in world_fit.entries(m, maps) if tuple(wp['at']) in e_['cells']), dict(at=tuple(wp['at'])))
                    d = min(found, key=lambda p: math.hypot(world_fit.door_face(p)[0] - world_fit.entry_face(at, p['opening'])[0],
                                                            world_fit.door_face(p)[1] - world_fit.entry_face(at, p['opening'])[1]))
                    fx, fz = world_fit.door_face(d)
                    tx, tz = world_fit.entry_face(at, d['opening'])
                    e.update(door=[round(fx, 2), round(fz, 2)], opening=d['opening'], face=[tx, tz],
                             tiles_off=round(math.hypot(fx - tx, fz - tz), 2))
                else:
                    e['door'] = 'door not known from the file'
                entries.append(e)
        # The buildings' ground footprints: the area's drawn boxes, or the kit's house and lab props.
        buildings = [list(b) for b in boxes_of[i]] if i in lg else [
            [p['at'][0] - 0.5, p['at'][0] + p['size'][0] - 0.5, p['at'][1] - 0.5, p['at'][1] + p['size'][1] - 0.5]
            for p in m.get('props', []) if p.get('kind') in ('house', 'lab')]
        report['maps'][i] = dict(census=(census(m, mats_of[i], heights_of[i]) if i in lg else {}), blocked_not_drawn=blocked, open_looks_blocked=looks, faces=faces, walk_through=through, doors=entries, filled=filled,
                                    unclassified=[dict(tilesets=m['tilesets'], metatile=k, count=n) for k, n in sorted(unclassified.items(), key=lambda kv: -kv[1])], buildings=buildings,
                                 porch_walls=[[list(c), list(s)] for c, s in walls], porch_free_faces=free_faces(m, rows, walls),
                                 # Lips: on a map whose ground is FireRed's own (Route 1), and (W2) on every map
                                 # dressed with the kit alone, along the top of its ledge blocks.
                                 ledges=ledges(m, heights_of[i], True,
                                               ridge=i not in lg))
    # (b) seams: each connection between two outdoor maps, along the shared edge.
    report['seams'] = [seam(maps[i], maps[j], c, heights_of, lambda m, cell, direction: gaps[(m['id'], cell, direction)], scenery)
                       for i, j, c in plan]
    if a.json:
        json.dump(report, open(a.json, 'w', encoding='utf-8'), indent=1)
    write_markdown(report, a.out)
    print('wrote', a.out)
    return 0


# The way each jump behaviour is jumped: the importer's own table (ledge_rule.LEDGE_DROPS, world_fill.rs ledge_drop).
LEDGE_DROPS = ledge_rule.LEDGE_DROPS
# The height a kit map's ledge ridge rises to at its jump edge (D-360): one number, read from world_fill.rs.
def _kit_ledge_top():
    import re
    src = open(os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'src', 'world_fill.rs'), encoding='utf-8').read()
    return float(re.search(r'pub const KIT_LEDGE_TOP: f32 = ([0-9.]+);', src).group(1))


KIT_LEDGE_TOP = _kit_ledge_top()


def ledges(m, heights, lips, ridge=False):
    """(d) Every ledge cell, whichever way it is jumped (read from its behaviour code; the cut's section 3): the drop
    across its jump edge, whether the ground has its own ledge there (the importer's rule) and whether the game draws its lip (world_fill.rs ledge_runs). On a map whose ground has the
    heights the drop is the real step in that ground; on a map dressed with the kit alone (`ridge`) the ground is
    flat and the drop is the ledge cell's own ridge, KIT_LEDGE_TOP at the jump edge (D-360)."""
    out = []
    w = len(m['tiles'][0])
    for z, row in enumerate(m['tiles']):
        for x, ch in enumerate(row):
            d = LEDGE_DROPS.get(m['behaviors'][z * w + x]) if ch == 'L' else None
            if not d:
                continue
            if ridge:
                drop = KIT_LEDGE_TOP
                stepped = True      # the kit's own ridge is the ledge
            else:
                drop = heights.sample(x + 0.3 * d[0], z + 0.3 * d[1]) - heights.sample(x + 0.7 * d[0], z + 0.7 * d[1])
                # The importer's rule (import_letsgo_field.ledge_ground): the ground has its own ledge here when it falls across the whole
                # jump (ledge_stepped) or, in a town, from the upper cell to the foot cell (model_steps). No number of the report's own.
                stepped = ledge_rule.ledge_stepped(heights.res, heights.grid, x, z, d) or (
                    ledge_rule.town(m) and ledge_rule.model_steps(heights.grid, heights.res, x, z, d))
            out.append(dict(tile=[x, z], drop=round(drop, 2), stepped=stepped, lip=bool(lips), way='ridge' if ridge else 'ground',
                            jump={(1, 0): 'east', (-1, 0): 'west', (0, -1): 'north', (0, 1): 'south'}[d]))
    return out


def edge_cells(m, direction):
    w, h = len(m['tiles'][0]), len(m['tiles'])
    return {'up': [(x, 0) for x in range(w)], 'down': [(x, h - 1) for x in range(w)],
            'left': [(0, z) for z in range(h)], 'right': [(w - 1, z) for z in range(h)]}[direction]


def ground_edge(m, mid, heights, tris, overlay):
    """Height of the ground at an edge cell, and how far short of the map's edge the ground ends (0 when FireRed's own
    tiles are the ground)."""
    return (heights.at(*mid) if heights else 0.0)


def seam_cells(a, b, c):
    """The cells along a connection a -> b (FireRed's map connection: direction c['direction'], offset c['offset']): [((x, z) in a,
    (bx, bz) in b)], the edge cells of a whose cell across the edge lies in b."""
    d = c['direction']
    out = []
    for (x, z) in edge_cells(a, d):
        if d in ('up', 'down'):
            bx, bz = x - c['offset'], (len(b['tiles']) - 1 if d == 'up' else 0)
        else:
            bx, bz = (len(b['tiles'][0]) - 1 if d == 'left' else 0), z - c['offset']
        if 0 <= bx < len(b['tiles'][0]) and 0 <= bz < len(b['tiles']):
            out.append(((x, z), (bx, bz)))
    return out


def seam_plan(order, maps):
    """The seams the report measures, in its order: [(a, b, connection)], one for each pair of outdoor maps a connection joins."""
    plan = []
    for i in order:
        for c in maps[i]['connections']:
            j = c['map']
            if j not in maps or maps[j]['indoor'] or (j, i) in [(a, b) for a, b, _ in plan]:
                continue
            plan.append((i, j, c))
    return plan


def seam_queries(plan, maps):
    """{map: {(edge cell, direction)}}: the own_ground_gap each seam of `plan` asks of each of its two maps."""
    out = {}
    for i, j, c in plan:
        d = c['direction']
        opposite = {'up': 'down', 'down': 'up', 'left': 'right', 'right': 'left'}[d]
        for cell, bcell in seam_cells(maps[i], maps[j], c):
            out.setdefault(i, set()).add((cell, d))
            out.setdefault(j, set()).add((bcell, opposite))
    return out


def edge_gaps(m, asked, tris_of, scenery, heights):
    """{(map, edge cell, direction): own_ground_gap} for the edge cells the seams ask of map m (`asked`, from seam_queries), measured
    while m's own triangles are read (tris_of holds m's only)."""
    return {(m['id'], cell, d): own_ground_gap(m, cell, d, tris_of, scenery, heights) for cell, d in sorted(asked)}


def seam(a, b, c, heights_of, gap, scenery):
    """A connection a -> b in direction c['direction'] with offset c['offset'] (FireRed's map connection). `gap(map, cell, direction)` is
    own_ground_gap of that map at that edge cell."""
    d = c['direction']
    opposite = {'up': 'down', 'down': 'up', 'left': 'right', 'right': 'left'}[d]
    rows = []
    for (x, z), (bx, bz) in seam_cells(a, b, c):
        # The heights at the shared edge itself, as the game stands on them (just inside each map).
        ea, eb = world_fit.edge_point(a, (x, z), d), world_fit.edge_point(b, (bx, bz), opposite)
        ins = {'up': (0, 0.01), 'down': (0, -0.01), 'left': (0.01, 0), 'right': (-0.01, 0)}
        ha = heights_of[a['id']].sample(ea[0] + ins[d][0], ea[1] + ins[d][1]) if heights_of.get(a['id']) else 0.0
        hb = heights_of[b['id']].sample(eb[0] + ins[opposite][0], eb[1] + ins[opposite][1]) if heights_of.get(b['id']) else 0.0
        ga = gap(a, (x, z), d)
        gb = gap(b, (bx, bz), opposite)
        wa, wb = len(a['tiles'][0]), len(b['tiles'][0])
        both = a['tiles'][z][x] not in 'XW' and b['tiles'][bz][bx] not in 'XW'
        # BUG-ddda6afb (the steps along a cell): the step at the cell's middle hides a ground that rises and falls inside the cell. `along`: the greatest
        # step over the cell's width in sixteenths of a tile, the points a player's feet cross at.
        along = 0.0
        for q in range(-7, 8):
            u = (q * 0.0625, 0.0) if d in ('up', 'down') else (0.0, q * 0.0625)
            if heights_of.get(a['id']) and heights_of.get(b['id']):
                along = max(along, abs(heights_of[b['id']].sample(eb[0] + u[0] + ins[opposite][0], eb[1] + u[1] + ins[opposite][1])
                                       - heights_of[a['id']].sample(ea[0] + u[0] + ins[d][0], ea[1] + u[1] + ins[d][1])))
        rows.append(dict(a_tile=[x, z], b_tile=[bx, bz], open=both, gap=round(ga + gb, 2), step=round(hb - ha, 2), along=round(along, 2),
                         a_ground=ground_kind(a, x, z, scenery), b_ground=ground_kind(b, bx, bz, scenery),
                         a_metatile=a['cells'][z * wa + x] & 0x3ff, b_metatile=b['cells'][bz * wb + bx] & 0x3ff))
    return dict(a=a['id'], b=b['id'], direction=d, offset=c['offset'], rows=rows)


def own_ground_gap(m, cell, direction, tris_of, scenery, heights=None):
    """How far the map's own ground stops short of its edge at this cell: 0 for FireRed's ground (it fills every cell);
    for a Let's Go area with its own ground, the distance from the map edge to the outermost low triangle near the cell,
    or 0 where the game draws ground for the model's holes there (they reach past the edge, presentation.rs)."""
    i = m['id']
    if i not in scenery or scenery[i].get('overlay'):
        return 0.0
    x, z = cell
    holes = getattr(heights, 'holes', None)
    if holes:
        res = heights.res
        rows, cols = len(holes), len(holes[0])
        def filled(j, k):
            return any(holes[jj][kk] for jj in range(max(0, j - 1), min(rows, j + 2)) for kk in range(max(0, k - 1), min(cols, k + 2)))
        if direction in ('up', 'down'):
            j = 0 if direction == 'up' else rows - 1
            ks = [k for k in range(int(round(x * res)), int(round((x + 1) * res))) if 0 <= k < cols]
            if ks and all(filled(j, k) for k in ks):
                return 0.0
        else:
            k = 0 if direction == 'left' else cols - 1
            js = [j for j in range(int(round(z * res)), int(round((z + 1) * res))) if 0 <= j < rows]
            if js and all(filled(j, k) for j in js):
                return 0.0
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
         f"{len(r['letsgo_areas'])} map(s) have Let's Go areas; every other outdoor map ({len(r['kit_maps'])}) is kit pieces.", "",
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
    work = {}
    for i, m in r['maps'].items():
        for u in m['unclassified']:
            ts = tuple(u['tilesets'])
            key = (ts[:1] if u['metatile'] < 640 else ts, u['metatile'])   # a primary metatile is the same in every secondary tileset
            work[key] = work.get(key, 0) + u['count']
    L += ["## (a'') Blocked cells with no kind yet (drawn as nothing): the work list for tools/import_world.py KIND_ANCHORS", "",
          "| Tileset | Metatile | Cells |", "|---|---|---|"]
    L += [f"| {', '.join(t)} | {mt if mt < 640 else f'secondary {mt - 640}'} | {n} |" for (t, mt), n in sorted(work.items(), key=lambda kv: -kv[1])]
    L += [""]
    L += ["## (a') Open, looks blocked (over half covered by something over 0.25 tiles high)", ""]
    for i, m in r['maps'].items():
        if m['open_looks_blocked']:
            L.append(f"- **{i}** ({len(m['open_looks_blocked'])}): " + ", ".join(f"{b['tile']} {b['covered']}" for b in m['open_looks_blocked']))
    L += ["", "## (b) Seams", ""]
    for s in r['seams']:
        bad = [x for x in s['rows'] if x['gap'] != 0 or x['step'] != 0 or x['a_ground'].split(' (')[1] != x['b_ground'].split(' (')[1]]
        walk = [x for x in s['rows'] if x.get('open')]
        off = [x for x in walk if abs(x['gap']) > 0.01 or abs(x['step']) > 0.01]
        L.append(f"### {s['a']} -> {s['b']} ({s['direction']}, offset {s['offset']}): {len(s['rows'])} tiles, {len(bad)} with a gap, a step or two sources; "
                 f"open in both: {len(walk)}, of them {len(off)} with a gap or a step over 0.01")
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
            L.append(f"- **{i}**: " + "; ".join((f"{d['tile']} -> {d['to']}: arrives only, drawn with its doorway {d['doorway']}" if d.get('kind') == 'arrival' else
                                             f"{d['tile']} -> {d['to']}: {d.get('kind', 'door')} {d['door']} against the tile's face {d['face']}, {d['tiles_off']} tiles off") for d in known)
                     + (("; " if known else "") + f"{len(unknown)} door not known from the file" if unknown else ""))
    L += ["", "## (d) Ledges (drop across the jump edge, east, west or south; lip drawn; the real step or the ledge's ridge)", ""]
    for i, m in r['maps'].items():
        if m.get('ledges'):
            low = [x for x in m['ledges'] if not x['stepped']]
            nolip = [x for x in m['ledges'] if not x['lip']]
            side = sum(1 for x in m['ledges'] if x.get('jump') in ('east', 'west'))
            ridge = sum(1 for x in m['ledges'] if x.get('way') == 'ridge')
            L.append(f"- **{i}**: {len(m['ledges'])} ledge cells ({side} east or west; {ridge} drawn as the ledge's ridge, "
                     f"{len(m['ledges']) - ridge} as a step in the map's own ground), {len(low)} the ground has no ledge at (the importer's rule), {len(nolip)} without a lip")
    L += ["", "## Filled by the game (world_fill.rs)", ""]
    for i, m in r['maps'].items():
        if m.get('filled'):
            kinds = {}
            for f in m['filled']:
                kinds[f['kind']] = kinds.get(f['kind'], 0) + 1
            L.append(f"- **{i}**: {len(m['filled'])} cells: " + ", ".join(f"{n} {k}" for k, n in sorted(kinds.items())))
    open(out, 'w', encoding='utf-8').write("\n".join(L) + "\n")


if __name__ == '__main__':
    sys.exit(main())
