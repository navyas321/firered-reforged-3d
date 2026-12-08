"""C39: every tree, hedge and boulder Let's Go places stands on the ground the game draws: the census of the imported field scenes.

A piece and the one vertex it stands on (its foot) are the importer's own (scenery_kinds.standing_piece, is_foot_part, foot; gf2glb.standing_seats):
the standing triangles of one mesh node joined where they share a vertex's place; a tree stands on its trunk (its crown's cards hang from it and
are not read), a boulder on its rock, a hedge on all of it; the foot is the lowest such vertex, of the lowest the one of least x, then z.

On a map drawn on FireRed's ground (the manifest's `ground: firered`) the importer sets each foot on that ground (gf2glb `stand`): the foot's
height is the height grid's at its place (`<map>_height.json`, read as the game reads it: models.rs Heights::at, terrain.sample), divided by the
scene's scale and kept as the file keeps it (32-bit), to the last bit. Anything else is off the ground. On a map that keeps the model's own ground
the importer moves every piece with that ground (one offset), so a foot stands where Let's Go stood it: a piece floats when its foot is above the
highest ground the scene draws at its place (the height grid where the scene draws none). The map's ramp is not applied to either side: the game
turns the scene and tilts the grid by the same ramp about the same centre (models.rs scene_transform, Heights::tilt).

usage: python float_census.py <assets dir>     (the folder that holds letsgo/scenery.json)
Prints one line per piece off the ground: map, cell, kind, node, gap (tiles). Exit 1 when any piece is off the ground. `on_firered_ground` and
`above_ground` take plain pieces and run anywhere (test_float_census.py).
"""
import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import scenery_kinds  # noqa: E402


def f32(v):
    """A height as the scene file keeps it (a 32-bit float)."""
    return struct.unpack('<f', struct.pack('<f', v))[0]


def pieces_of(node_triangles, shader_of):
    """[(kind, foot vertex)] of one mesh node's triangles [(material, (a, b, c))] (world places), as gf2glb.standing_seats makes them: the
    standing triangles joined where they share a vertex's place; each piece's foot from its foot parts. A tree piece with no trunk is a
    crown part when the node has a trunk (it moves with that trunk and is not read); otherwise it stands on its own lowest vertex."""
    tris = []
    for material, tri in node_triangles:
        lg = material.split('|')[0]
        kind = scenery_kinds.standing_piece(lg)
        if kind is not None:
            tris.append((kind, scenery_kinds.is_foot_part(kind, lg, shader_of.get(material)), tri))
    parent = {}

    def find(a):
        while parent.setdefault(a, a) != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a
    for _, _, (a, b, c) in tris:
        parent[find(b)] = find(a)
        parent[find(c)] = find(a)
    groups = {}
    for kind, is_foot, tri in tris:
        g = groups.setdefault(find(tri[0]), [None, [], []])
        g[0] = g[0] or kind
        (g[1] if is_foot else g[2]).extend(tri)
    trunked = any(kind == 'tree' and feet for kind, feet, _ in groups.values())
    out = []
    for kind, feet, rest in groups.values():
        if feet:
            out.append((kind, scenery_kinds.foot(feet)))
        elif not (kind == 'tree' and trunked):
            out.append((kind, scenery_kinds.foot(rest)))
    return out


def on_firered_ground(pieces, ground, scale):
    """[(kind, name, foot, gap)] for every piece whose foot is not on FireRed's ground: `ground(x, z)` the grid's height (tiles) at the foot's
    place, `scale` the scene's (tiles per model unit). The foot is on it when its height is scale times the ground's height in model units as a
    32-bit float, exactly as the importer wrote it (the file's 32-bit model height times the scale, as the scene's matrix gives it)."""
    out = []
    for kind, name, (x, y, z) in pieces:
        want = scale * f32(ground(x, z) / scale)
        if y != want:
            out.append((kind, name, (x, y, z), y - want))
    return out


def above_ground(pieces, surfaces):
    """[(kind, name, foot, gap)] for every piece whose foot is above the highest ground drawn at its place: `surfaces(x, z)` the heights there."""
    out = []
    for kind, name, (x, y, z) in pieces:
        top = max(surfaces(x, z))
        if y > top:
            out.append((kind, name, (x, y, z), y - top))
    return out


def inside(pieces, width, height):
    """The pieces whose foot stands on the map's cells: the game stands nothing on the scene past the map's edge (its grid is clamped there)."""
    return [p for p in pieces if -0.5 <= p[2][0] < width - 0.5 and -0.5 <= p[2][2] < height - 0.5]


class SceneGround:
    """The heights of the ground the scene draws, found by tile: `at(x, z)` is every surface's height there (a mound over a lawn is two), and
    the height grid's where the scene draws none."""

    def __init__(self, triangles, grid):
        self.cells, self.grid = {}, grid
        for t in triangles:
            for cx in range(int(min(v[0] for v in t) // 1), int(max(v[0] for v in t) // 1) + 1):
                for cz in range(int(min(v[2] for v in t) // 1), int(max(v[2] for v in t) // 1) + 1):
                    self.cells.setdefault((cx, cz), []).append(t)

    def at(self, x, z):
        out = []
        for (ax, ay, az), (bx, by, bz), (cx, cy, cz) in self.cells.get((int(x // 1), int(z // 1)), []):
            d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
            if d == 0:
                continue        # a triangle seen edge-on from above has no ground at any place
            l1 = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
            l2 = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
            l3 = 1 - l1 - l2
            if min(l1, l2, l3) >= 0:
                out.append(l1 * ay + l2 * by + l3 * cy)
        return out or [self.grid(x, z)]


def read_scene(path):
    """({node: [(material, triangle)]} of the scene's mesh nodes, [ground triangles], the scene's scale) in the file's world (tiles)."""
    import world_fit
    b = open(path, 'rb').read()
    j = json.loads(b[20:20 + struct.unpack_from('<I', b, 12)[0]])
    shader_of = {m.get('name', ''): ((m.get('extras') or {}).get('lg') or {}).get('shader') for m in j.get('materials', [])}
    root = [n for n in j['nodes'] if n.get('name') == 'letsgo_root']
    scale = root[0].get('scale', [1, 1, 1])[1] if root else 1.0
    nodes, ground = {}, []
    for node, mat, tri in world_fit.glb_triangles(path, materials=True, pictures=True):
        lg = mat.split('|')[0]
        if scenery_kinds.standing_piece(lg) is not None:
            nodes.setdefault(node, []).append((mat, tri))       # (a boulder's rock is ground's kind outdoors, but it stands on the ground)
        elif scenery_kinds.is_ground(lg):
            ground.append(tri)
    return nodes, ground, scale, shader_of


def main(assets, listing=True):
    import terrain
    manifest = json.load(open(os.path.join(assets, 'letsgo', 'scenery.json'), encoding='utf-8'))
    total, bad = 0, 0
    for mid in sorted(manifest):
        hp = os.path.join(assets, 'letsgo', mid + '_height.json')
        if not os.path.exists(hp):
            continue
        hj = json.load(open(hp, encoding='utf-8'))
        grid = lambda x, z, hj=hj: terrain.sample(hj['res'], hj['grid'], x, z)
        firered = manifest[mid].get('ground') == 'firered'
        for e in manifest[mid].get('scenes', []):
            nodes, gv, scale, shader_of = read_scene(os.path.join(assets, e['path']))
            pieces = [(kind, node.rsplit('/', 1)[-1], f) for node, tris in nodes.items() for kind, f in pieces_of(tris, shader_of)]
            pieces = inside(pieces, hj['width'], hj['height'])
            if not pieces:
                continue
            total += len(pieces)
            off = on_firered_ground(pieces, grid, scale) if firered else above_ground(pieces, SceneGround(gv, grid).at)
            for kind, name, (x, y, z), gap in off:
                bad += 1
                if listing:
                    print(f'{mid} cell ({round(x)}, {round(z)}) {kind} node {name}: {gap:+.6f} tile(s) {"off FireRed" if firered else "over the"}'
                          f' ground (scene {os.path.basename(e["path"])})')
    print(f'float census: {total} tree/hedge/boulder pieces, {bad} off the ground')
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1], listing=True))
