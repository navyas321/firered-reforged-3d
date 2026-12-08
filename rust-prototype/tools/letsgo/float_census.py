"""C39: every tree, hedge and boulder Let's Go places sits on the ground the game uses: the census of the imported field scenes.

The ground a piece stands on is what the game draws under it: the scene's own ground triangles (the same ones the import measures its height grid
`<map>_height.json` from, `scenery.ground` in the game), so a mound, a bank or a step the scene draws under a tree is ground the tree stands on,
where the grid (which keeps one height per sample, and clamps beyond the map's edge) may say otherwise. A piece is the triangles of one node of a
scene (`<map>_N.glb` of the manifest, scenery.json) of a standing kind: a tree, a hedge or plant (kind prop, plant material) or a boulder
(a rock material named rock<N>, which outdoors is also drawn into the ground, so only its own node counts). Its base is its lowest point
under its footprint's middle; it floats (or sinks) when that base is more than TOLERANCE off every ground surface there. Where the scene draws
no ground under it (a piece past the scene's ground), the height grid is read as the game reads it (models.rs Heights::at).

usage: python float_census.py <assets dir> [--list]     (the folder that holds letsgo/scenery.json)
Prints one line per offender: map, cell, kind, node name, gap. Exit 1 when any piece is off the ground. `census` takes plain pieces
and a ground function and runs anywhere (test_float_census.py).
"""
import json
import os
import re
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
    plus `offset` (`ground` gives one height, or the list of the surfaces there: the nearest counts)."""
    out = []
    for kind, name, verts in pieces:
        low = min(v[1] for v in verts)
        feet = [v for v in verts if v[1] <= low + 0.25]
        x, z = sum(v[0] for v in feet) / len(feet), sum(v[2] for v in feet) / len(feet)
        under = ground(x, z)
        # One height, or every surface the scene draws there: the piece rests on the nearest.
        gap = min((low - (u + offset) for u in (under if isinstance(under, (list, tuple)) else [under])), key=abs)
        if abs(gap) > tolerance:
            out.append((kind, name, (round(x, 2), round(z, 2)), round(gap, 3)))
    return out


# What a tree stands on is its stem: the leaves, the leaf cards and the shadow decal are drawn round and under it (the shadow table lies on the
# ground, the card hangs from the crown) and say nothing about where the foot is. A boulder's foot is its rock part, not the grass blend that
# shares its vertices.
STEM = re.compile(r'stem|trunk|bark|root', re.I)
NOT_FOOT = re.compile(r'shadow|leaf|card|grass', re.I)


def foot_vertices(kind, parts):
    """The vertices a piece's foot is the lowest of: [(material, [vertices])] of the node -> vertices. A tree: its stem's (all of its pieces when
    it has no stem material, minus shadow, leaf and card parts); a hedge: all; a boulder: its rock part (the part whose material is not a grass)."""
    if kind == 'tree':
        stems = [v for m, v in parts if STEM.search(m.split('|')[-1])]
        if stems:
            return [x for v in stems for x in v]
        rest = [v for m, v in parts if not NOT_FOOT.search(m)] or [v for _, v in parts]
        return [x for v in rest for x in v]
    if kind == 'boulder':
        rock = [v for m, v in parts if not NOT_FOOT.search(m.split('|')[-1])] or [v for _, v in parts]
        return [x for v in rock for x in v]
    return [x for _, v in parts for x in v]


def read_scene(path):
    """([(kind, node, [foot vertices])] of the standing pieces, [triangles of the ground]), positions in tiles with the file's node matrices
    applied (world_fit.glb_triangles). A piece is the triangles of one mesh node, see foot_vertices.
    The map's ramp is not applied to either: the game turns the scene by the map's ramp and tilts the height grid by the same ramp
    (models.rs scene_transform / Heights::tilt, both about the map's centre), so a piece's gap to the ground is the same with and without it, and
    the level the game lifts both by drops out the same way."""
    import world_fit
    parts, ground = {}, []
    for node, mat, tri in world_fit.glb_triangles(path, materials=True, pictures=True):
        kind = piece_kind(mat)
        if kind is not None:
            parts.setdefault((node, kind), {}).setdefault(mat, []).extend(tri)
        elif scenery_kinds.is_ground(mat):
            ground.append(tri)
    # A node holds every tree (or hedge, or boulder) of one model batch, spread over the map: each stem, hedge or rock that stands apart is a piece.
    pieces = [(kind, node.rsplit('/', 1)[-1], one) for (node, kind), ms in parts.items() for one in separate(foot_vertices(kind, list(ms.items())))]
    return pieces, ground


def inside(pieces, height_json):
    """The pieces whose foot stands on the map (the height grid's tiles, half a tile over): the game's ground is the grid there, and the area's
    scene past the map's edge is scenery the game never stands anything on (the grid is clamped to its edge there)."""
    w, h = height_json['width'], height_json['height']
    out = []
    for kind, name, verts in pieces:
        low = min(v[1] for v in verts)
        feet = [v for v in verts if v[1] <= low + 0.25]
        x, z = sum(v[0] for v in feet) / len(feet), sum(v[2] for v in feet) / len(feet)
        if -0.5 <= x < w - 0.5 and -0.5 <= z < h - 0.5:
            out.append((kind, name, verts))
    return out


def separate(vertices):
    """The vertices (three to a triangle) split into the connected pieces the triangles make, by the vertices they share."""
    parent = {}

    def find(a):
        while parent.setdefault(a, a) != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a
    key = [(round(v[0], 3), round(v[1], 3), round(v[2], 3)) for v in vertices]
    for i in range(0, len(key) - 2, 3):
        parent[find(key[i + 1])] = find(key[i])
        parent[find(key[i + 2])] = find(key[i])
    groups = {}
    for v, k in zip(vertices, key):
        groups.setdefault(find(k), []).append(v)
    return list(groups.values())


class SceneGround:
    """The heights of the ground the scene draws, found by tile: `at(x, z)` is every surface's height there (a mound over a lawn is two)."""

    def __init__(self, triangles, grid=None):
        self.cells, self.grid = {}, grid
        for t in triangles:
            for cx in range(int(min(v[0] for v in t) // 1), int(max(v[0] for v in t) // 1) + 1):
                for cz in range(int(min(v[2] for v in t) // 1), int(max(v[2] for v in t) // 1) + 1):
                    self.cells.setdefault((cx, cz), []).append(t)

    def at(self, x, z):
        out = []
        for (ax, ay, az), (bx, by, bz), (cx, cy, cz) in self.cells.get((int(x // 1), int(z // 1)), []):
            d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
            if abs(d) < 1e-9:
                continue
            l1 = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
            l2 = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
            l3 = 1 - l1 - l2
            if min(l1, l2, l3) >= -1e-6:
                out.append(l1 * ay + l2 * by + l3 * cy)
        if not out and self.grid is not None:
            out.append(self.grid(x, z))
        return out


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
            off = 0.0
            scene_ground = SceneGround(gv, ground)
            pieces = inside(pieces, hj)
            total += len(pieces)
            for kind, name, (x, z), gap in census(pieces, scene_ground.at, off):
                bad += 1
                if listing:
                    print(f'{mid} cell ({round(x)}, {round(z)}) {kind} node {name}: {gap:+.3f} tile(s) off the ground (offset {off:+.3f}, scene {os.path.basename(e["path"])})')
    print(f'float census: {total} tree/hedge/boulder pieces, {bad} more than {TOLERANCE} off the ground')
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1], listing=True))
