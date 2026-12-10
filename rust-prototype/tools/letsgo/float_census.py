"""C39: every tree, hedge and boulder Let's Go places stands on the ground the game draws: the census of the imported field scenes.

A piece and the one vertex it stands on (its foot) are the importer's own (scenery_kinds.standing_pieces, read from the file by standing_glb):
the standing triangles of one mesh node joined where they share a vertex or a place; a tree stands on its trunk (its crown's cards hang from it
and are not read), a boulder on its rock, a hedge on all of it; the foot is the lowest such vertex, of the lowest the one of least x, then z.

On a map drawn on FireRed's ground (the manifest's `ground: firered`), and in every map's fills (`fills: true`: each fill thing is set down
piece by piece, standing_glb.seat_fill), the importer sets each foot on the height grid (`<map>_height.json`, read as the game reads it:
models.rs Heights::at, terrain.sample) at its world place: its world height is exactly standing_glb.on_ground of its node's matrix and that
height, the height the file can hold nearest it. Anything else is off the ground. On a map that keeps the model's own ground the importer moves
every piece with that ground (one offset), so a foot stands where Let's Go stood it: a piece floats when its foot is above the highest ground
the scene draws at its place (the height grid where the scene draws none). The map's ramp is not applied to either side: the game turns the
scene and tilts the grid by the same ramp about the same centre (models.rs scene_transform, Heights::tilt).

usage: python float_census.py <assets dir>     (the folder that holds letsgo/scenery.json)
Prints one line per piece off the ground: map, cell, kind, node, gap (tiles). Exit 1 when any piece is off the ground. `on_the_grid`,
`above_ground` and `inside` take plain pieces and run anywhere (test_float_census.py).
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import scenery_kinds  # noqa: E402
import standing_glb  # noqa: E402
from standing_glb import f32, on_ground  # noqa: E402,F401


def on_the_grid(pieces, ground):
    """[(kind, name, foot, gap)] for every piece [(kind, name, foot, world matrix)] whose foot is not on the height grid: `ground(x, z)` the
    grid's height (tiles) at the foot's place. On it means its height is on_ground(matrix, that height), to the last bit."""
    out = []
    for kind, name, (x, y, z), m in pieces:
        want = on_ground(m, ground(x, z))
        if y != want:
            out.append((kind, name, (x, y, z), y - want))
    return out


def above_ground(pieces, surfaces):
    """[(kind, name, foot, gap)] for every piece whose foot is above the highest ground drawn at its place: `surfaces(x, z)` the heights there."""
    out = []
    for kind, name, (x, y, z) in (p[:3] for p in pieces):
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
    """([(kind, node, foot, world matrix)] of the scene's standing pieces that stand on a foot (a crown hangs from its trunk), [ground
    triangles]) in the file's world (tiles)."""
    import world_fit
    g = standing_glb.Glb(path)
    pieces = []
    for nodes, names, m in g.mesh_nodes():
        got, places, _ = g.pieces(nodes[-1], m)
        pieces += [(p['kind'], names.rsplit('/', 1)[-1] + '#' + str(nodes[-1]), places[p['foot']], m) for p in got if p['foot'] is not None]
    ground = [tri for _, mat, tri in world_fit.glb_triangles(path, materials=True)
              if scenery_kinds.standing_piece(mat) is None and scenery_kinds.is_ground(mat)]
    return pieces, ground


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
            pieces, gv = read_scene(os.path.join(assets, e['path']))
            pieces = inside(pieces, hj['width'], hj['height'])
            if not pieces:
                continue
            total += len(pieces)
            exact = firered or e.get('fills')
            off = on_the_grid(pieces, grid) if exact else above_ground(pieces, SceneGround(gv, grid).at)
            for kind, name, (x, y, z), gap in off:
                bad += 1
                if listing:
                    print(f'{mid} cell ({round(x)}, {round(z)}) {kind} node {name}: {gap:+.6f} tile(s) {"off the grid" if exact else "over the"}'
                          f' ground (scene {os.path.basename(e["path"])})')
    print(f'float census: {total} tree/hedge/boulder pieces, {bad} off the ground')
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1], listing=True))
