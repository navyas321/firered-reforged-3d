"""C39: every tree, hedge and boulder Let's Go places stands on the ground the game draws: the census of the imported field scenes.

A piece and the one vertex it stands on (its foot) are the importer's own (scenery_kinds.standing_pieces, read from the file by standing_glb):
the standing triangles of one mesh node joined where they share a vertex or a place; a tree stands on its trunk (its crown's cards hang from it
and are not read), a boulder on its rock, a hedge on all of it; the foot is the lowest such vertex, of the lowest the one of least x, then z.

On a map drawn on FireRed's ground (the manifest's `ground: firered`), and in the fills (`fills: true`: each fill thing is set down
piece by piece, standing_glb.seat_fill) of such a map and of a cave, the importer sets each foot on the height grid (`<map>_height.json`, read
as the game reads it: models.rs Heights::at, terrain.sample) at its world place: its world height is exactly standing_glb.on_ground of its node's
matrix and that height, the height the file can hold nearest it. Anything else is off the ground. The fills of a map that keeps its own ground,
outdoors, stand the same way on the ground the game draws at the foot (BUG-b38add71: terrain.DrawnGround of the map's other scenes, the grid
where the game draws its own; it reads FireRed's water cells from world.json). On a map that keeps the model's own ground the importer moves
every piece with that ground (one offset), so a foot stands where Let's Go stood it: a piece floats when its foot is above the highest ground
the scene draws at its place (the height grid where the scene draws none). The map's ramp is not applied to either side: the game turns the
scene and tilts the grid by the same ramp about the same centre (models.rs scene_transform, Heights::tilt).

A card grove (a mesh node of tree cards with no trunk: nothing in the file says which cards are one tree, so each card is not a tree) is ONE standing
piece per node, its foot the node's lowest vertex, on every map: the importer keeps each card's height over the ground (scenery_kinds.standing_seats),
so the grove is read as authored, as a whole, against the ground the scene draws (above_ground; the height grid where it draws none). The report names
every such node as "card grove, judged as one piece" and gives the gap of one whose lowest vertex Let's Go authored above the scene's ground. A grove is
LISTED with its gap, never counted as off the ground (it cannot fail the census; the gap's cause is not read here): its height over the ground is the importer's rule, kept by standing_seats and
checked by test_card_groves.py against the model, not here.

usage: python float_census.py <assets dir> [world.json] [map,map,...]     (the folder that holds letsgo/scenery.json; world.json defaults to
$FR3D_GAME_DATA's; the maps, to read only those)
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


def grove(got, places, name, m):
    """The card grove of a mesh node's pieces `got` as one piece (kind, name, foot, world matrix), its cards counted in `name`: its foot is the lowest
    vertex of all its cards (of the lowest the one of least x, then z); None when the node has no card (a tree piece of a mesh with no trunk)."""
    verts = {v for p in got if p['card'] for v in p['verts']}
    if not verts:
        return None
    foot = min(verts, key=lambda v: (places[v][1], places[v][0], places[v][2]))
    return ('tree', f'{name} [card grove, {sum(p["card"] for p in got)} cards]', places[foot], m)


def own_pieces(got, place, slack=0.05):
    """The pieces of a mesh node that stand on their own foot: a piece whose every vertex lies inside the horizontal span of another piece that stands
    lower, and no higher than that piece's top, is a branch the model drew on that trunk (it shares no vertex or place with it, so standing_pieces
    gives it a foot of its own, up the trunk): it is that tree's, not a tree in the air."""
    box = []
    for p in got:
        vs = [place(v) for v in p['verts']]
        box.append((min(v[0] for v in vs) - slack, max(v[0] for v in vs) + slack, min(v[2] for v in vs) - slack, max(v[2] for v in vs) + slack,
                    min(v[1] for v in vs), max(v[1] for v in vs)))
    out = []
    for i, p in enumerate(got):
        x0, x1, z0, z1, y0, y1 = box[i]
        held = any(j != i and b[0] <= x0 and x1 <= b[1] and b[2] <= z0 and z1 <= b[3] and b[4] < y0 <= b[5] for j, b in enumerate(box))
        if not held:
            out.append(p)
    return out


def read_scene(path):
    """([(kind, node, foot, world matrix)] of the scene's standing pieces that stand on a foot (a crown hangs from its trunk; a card of a card
    grove is not one), [ground triangles], [the card groves, one piece per node (`grove`)]) in the file's world (tiles)."""
    import world_fit
    g = standing_glb.Glb(path)
    pieces, groves = [], []
    for nodes, names, m in g.mesh_nodes():
        got, places, _ = g.pieces(nodes[-1], m)
        name = names.rsplit('/', 1)[-1] + '#' + str(nodes[-1])
        pieces += [(p['kind'], name, places[p['foot']], m) for p in own_pieces([q for q in got if q['foot'] is not None and not q['card']], places.__getitem__)]
        one = grove(got, places, name, m)
        if one is not None:
            groves.append(one)
    ground = [tri for _, mat, tri in world_fit.glb_triangles(path, materials=True)
              if scenery_kinds.standing_piece(mat) is None and scenery_kinds.is_ground(mat)]
    return pieces, ground, groves


def main(assets, listing=True, world=None, only=None):
    import terrain
    manifest = json.load(open(os.path.join(assets, 'letsgo', 'scenery.json'), encoding='utf-8'))
    world = world or os.path.join(os.environ.get('FR3D_GAME_DATA', ''), 'world.json')
    maps = {m['id']: m for m in json.load(open(world, encoding='utf-8'))['maps']} if os.path.exists(world) else {}
    total, bad, grove_nodes, authored = 0, 0, 0, 0
    for mid in sorted(manifest):
        if only and mid not in only:
            continue
        hp = os.path.join(assets, 'letsgo', mid + '_height.json')
        if not os.path.exists(hp):
            continue
        hj = json.load(open(hp, encoding='utf-8'))
        grid = lambda x, z, hj=hj: terrain.sample(hj['res'], hj['grid'], x, z)
        firered = manifest[mid].get('ground') == 'firered'
        fm = maps.get(mid, {})
        own = not firered and not manifest[mid].get('cave') and fm.get('map_type') != 'MAP_TYPE_UNDERGROUND'
        drawn = []

        def drawn_ground(mid=mid, hj=hj, tiles=fm.get('tiles') or []):
            """The ground the game draws on this map (terrain.DrawnGround), read once: its scenes other than the fills."""
            if not drawn:
                floor = [os.path.join(assets, s['path']) for s in manifest[mid]['scenes'] if not s.get('fills')]
                water = lambda cx, cz: 0 <= cz < len(tiles) and 0 <= cx < len(tiles[0]) and tiles[cz][cx] == 'W'
                drawn.append(terrain.DrawnGround(terrain.up_ground(floor), hj['res'], hj['grid'], hj.get('holes'), water).at)
            return drawn[0]
        for e in manifest[mid].get('scenes', []):
            pieces, gv, groves = read_scene(os.path.join(assets, e['path']))
            pieces, kept = inside(pieces, hj['width'], hj['height']), inside(groves, hj['width'], hj['height'])
            if listing:
                for kind, name, (x, y, z), m in (g for g in groves if g not in kept):
                    print(f'{mid} cell ({round(x)}, {round(z)}) card grove, past the map\'s edge, not judged: node {name} (scene {os.path.basename(e["path"])})')
            groves = kept
            if not pieces and not groves:
                continue
            total += len(pieces) + len(groves)
            exact = firered or e.get('fills')
            on_drawn = e.get('fills') and own
            off = on_the_grid(pieces, drawn_ground() if on_drawn else grid) if exact else above_ground(pieces, SceneGround(gv, grid).at)
            hover = {g[1]: g[3] for g in above_ground(groves, SceneGround(gv, grid).at)}
            for kind, name, (x, y, z), m in groves:
                grove_nodes += 1
                authored += name in hover
                if listing:
                    print(f'{mid} cell ({round(x)}, {round(z)}) card grove, judged as one piece'
                          + (f", authored above the scene's ground by {hover[name]:.6f} tile(s)" if name in hover else '')
                          + f': node {name} (scene {os.path.basename(e["path"])})')
            for kind, name, (x, y, z), gap in off:
                bad += 1
                if listing:
                    print(f'{mid} cell ({round(x)}, {round(z)}) {kind} node {name}: {gap:+.6f} tile(s) '
                          f'{"off the drawn" if on_drawn else "off the grid" if exact else "over the"} ground (scene {os.path.basename(e["path"])})')
    print(f'float census: {total} tree/hedge/boulder pieces ({grove_nodes} of them card groves, each judged as one piece; {authored} authored above the scene\'s ground, not counted below), {bad} off the ground')
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1], listing=True, world=sys.argv[2] if len(sys.argv) > 2 and sys.argv[2] else None,
                  only=set(sys.argv[3].split(',')) if len(sys.argv) > 3 else None))
