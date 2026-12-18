"""cave-floor-plates (BUG-3d511dda): which up-facing rock of a cave is its FLOOR. A cave's floor is several layers (ground plane, terraces,
a pillar's stacked plates); 1.2.0 took every up-facing rock triangle as floor and its height map took the highest one, so a column's plates over
Victory Road 3F (44,21) hid RED and lifted the walking height there to 2.06 over a floor at 1.0. The rule (reports/cave-floor-design.md): per cell
the layers of what covers its four middle samples split where two heights are more than 0.3 apart; a one-layer cell is a seed; any other cell takes the
layer nearest its joined neighbours' levels; a rock triangle on a cell is floor only if it faces up by its winding and stands at most 0.3 over that level;
ONE floor feeds SF-10's floor keys and the height map. Made-up models, no game files: the cells are the real ones round the pillar."""
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import terrain  # noqa: E402

ROCK = 'cliff001_01_r010d01_gr'
GROUND = 'grass01_com'
ROOT = (0.0, 0.0, 1.0)          # model units are tiles
W, H = 47, 23


def sheet(cell, y, up=True):
    """The two triangles of a flat sheet over the whole of a cell, wound up (or down)."""
    x0, x1, z0, z1 = cell[0] - 0.5, cell[0] + 0.5, cell[1] - 0.5, cell[1] + 0.5
    a = [(x0, y, z0), (x0, y, z1), (x1, y, z0)]
    b = [(x1, y, z1), (x1, y, z0), (x0, y, z1)]
    return [tuple(a), tuple(b)] if up else [tuple(a[::-1]), tuple(b[::-1])]


def model(parts):
    """parts = [(material, [triangle, ...])]: one mesh, one poly a material, every vertex carrying the normal (0, 1, 0)."""
    pos, faces_of = [], []
    for name, tris in parts:
        faces = []
        for t in tris:
            faces += [len(pos), len(pos) + 1, len(pos) + 2]
            pos += list(t)
        faces_of.append((name, faces))
    data = b''.join(struct.pack('<3f', *p) + struct.pack('<3e', 0.0, 1.0, 0.0) for p in pos)
    mesh = dict(attrs=[dict(type=0, fmt=0, count=3), dict(type=1, fmt=1, count=3)], data=data,
                polys=[dict(material=i, faces=f) for i, (_, f) in enumerate(faces_of)])
    return dict(groups=[dict(mesh=0)], meshes=[mesh], materials=[dict(name=n) for n, _ in faces_of])


def build(layers):
    """layers = {cell: [(material, y, up)]}: the model with a sheet over each cell for each entry."""
    by = {}
    for cell, items in layers.items():
        for name, y, up in items:
            by.setdefault(name, []).extend(sheet(cell, y, up))
    return model(list(by.items()))


def floor_of(layers):
    cells = set(layers)
    joined = lambda a, b: a in cells and b in cells
    m = build(layers)
    return m, terrain.cave_floor(m, ROOT, W, H, lambda x, z: (x, z) in cells, joined)


def rock(*ys):
    return [(ROCK, y, True) for y in ys]


GROUND0 = [(GROUND, 0.0, True)]
PILLAR = GROUND0 + rock(1.0, 1.41, 2.15, 2.7, 4.3) + [(ROCK, 0.9, False)]      # (44,21): the real layers [0.0, 1.0, 1.41, 2.15, 2.7, 4.3] and an underside just under the floor


def pillar_layers():
    return {
        (41, 20): rock(0.4),                                    # seed: one layer
        (42, 20): GROUND0 + rock(0.4),
        (43, 20): GROUND0 + rock(1.0),
        (43, 21): GROUND0 + rock(1.0),
        (44, 20): GROUND0 + rock(1.0, 1.41, 2.15, 2.7, 4.28),
        (44, 21): PILLAR,
        (45, 20): rock(1.0),                                    # seeds of the terrace the pillar stands on
        (45, 21): rock(1.0),
    }


def test_a_pillars_stacked_plates_are_not_the_floor_of_its_cell():
    layers = pillar_layers()
    m, fl = floor_of(layers)
    assert fl.level[(44, 21)] == 1.0 and fl.level[(44, 20)] == 1.0, 'not the top plate (4.3) and not the ground plane under the terrace (0.0)'
    assert fl.level[(43, 20)] == 1.0 and fl.level[(43, 21)] == 1.0 and fl.level[(42, 20)] == 0.4
    tri = lambda y, up=True: sheet((44, 21), y, up)[0]
    assert fl.is_floor(tri(1.0)), 'the terrace sheet is the floor'
    assert not fl.is_floor(tri(1.41)) and not fl.is_floor(tri(4.3)) and not fl.is_floor(tri(2.7)), 'plates over it are no floor'
    assert not fl.is_floor(tri(0.9, up=False)), 'an underside is never floor'
    keys = terrain.floor_face_keys(m, ROOT, fl)
    key = lambda t: (round(sum(p[0] for p in t) / 3, 3), round(sum(p[2] for p in t) / 3, 3), round(max(p[1] for p in t), 3))
    assert key(tri(1.0)) in keys and key(tri(4.3)) not in keys and key(tri(1.41)) not in keys and key(tri(0.9, up=False)) not in keys
    res, grid = terrain.heightmap(m, ROOT, W, H, cave=True, walkable=lambda x, z: (x, z) in layers, floor=fl)
    assert terrain.sample(res, grid, 44, 21) == 1.0, 'the walking height of the cell is the floor, not the plate at 4.3'
    res, old = terrain.heightmap(m, ROOT, W, H, cave=True, walkable=lambda x, z: (x, z) in layers)
    assert terrain.sample(res, old, 44, 21) > 4.0, '1.2.0 read the top plate (the fault)'


def test_a_terrace_keeps_its_floor_and_no_cell_is_left_bare():
    """The lowest-layer mistake: A [0.0] - B [0.0, 1.0] - C [0.0, 1.0] - D [1.0] in a row. Cutting everything over the lowest layer would take the terrace away."""
    layers = {(0, 5): GROUND0, (1, 5): GROUND0 + rock(1.0), (2, 5): GROUND0 + rock(1.0), (3, 5): rock(1.0)}
    m, fl = floor_of(layers)
    assert set(fl.level) == set(layers), 'every cell has a level'
    assert fl.level[(0, 5)] == 0.0 and fl.level[(3, 5)] == 1.0
    assert fl.level[(2, 5)] == 1.0, 'a cell between two levels with equal pull keeps the surface walked on (the top), as 1.2.0'
    keys = terrain.floor_face_keys(m, ROOT, fl)
    assert any(round(k[2], 3) == 1.0 and 1.5 < k[0] < 2.5 for k in keys), 'the terrace sheet over C stays floor'
    res, grid = terrain.heightmap(m, ROOT, W, H, cave=True, walkable=lambda x, z: (x, z) in layers, floor=fl)
    for cell in layers:
        assert terrain.sample(res, grid, *cell) > -1e8 and terrain.sample(res, grid, *cell) in (0.0, 1.0), 'a floor under every cell'


def test_a_one_layer_cave_is_unchanged():
    """Mt. Moon B1F's shape: every cell has one layer: every up-facing key stays and the height map is what it was."""
    layers = {(x, 3): rock(0.5 + 0.1 * x) for x in range(6)}
    m, fl = floor_of(layers)
    assert all(fl.level[c] == layers[c][0][1] for c in layers)
    every = {(round(c[0], 3), round(c[1], 3), round(y, 3)) for c, items in layers.items() for _, y, _ in items}
    keys = terrain.floor_face_keys(m, ROOT, fl)
    assert len({k for k in keys if k[2] in {round(e[2], 3) for e in every}}) >= len(layers), 'every sheet is still floor'
    assert all(fl.is_floor(t) for c in layers for t in sheet(c, layers[c][0][1]))
    walk = lambda x, z: (x, z) in layers
    assert terrain.heightmap(m, ROOT, W, H, cave=True, walkable=walk, floor=fl) == terrain.heightmap(m, ROOT, W, H, cave=True, walkable=walk)


def test_a_cell_with_no_one_layer_neighbour_keeps_the_top():
    layers = {(5, 5): GROUND0 + rock(1.0), (6, 5): GROUND0 + rock(1.0)}
    _, fl = floor_of(layers)
    assert fl.level == {(5, 5): 1.0, (6, 5): 1.0}, 'an island of several layers keeps the top, as today'


def test_the_importer_joins_cells_by_firereds_walk_and_hands_one_floor_to_both_readers():
    """import_letsgo_field.cave_floor: cells joined when both walk, no ledge between; a cell beside a ledge ('L') is not joined to it."""
    import import_letsgo_field as ilf
    tiles = ['....L', '.....']
    fm = dict(id='x_cave', tiles=tiles, behaviors=[0] * 10)
    layers = {(0, 0): rock(0.4), (1, 0): GROUND0 + rock(0.4), (2, 0): rock(1.0), (3, 0): rock(1.0), (4, 0): rock(3.0)}
    m = build(layers)
    fl = ilf.cave_floor(fm, m, ROOT)
    assert fl.level[(1, 0)] == 0.4 and fl.level[(2, 0)] == 1.0
    assert (4, 0) in fl.level and fl.level[(4, 0)] == 3.0, 'a ledge cell keeps its own single layer'


def test_the_setup_row_names_the_cave_maps_whose_cut_or_height_the_rule_changes():
    """Measured (static, the rule on every cave model of the roots file against the 1.2.0 rule): every one of the 17 cave maps has keys cut or height samples moved."""
    import json
    import import_letsgo_field as ilf
    row = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'cave-floor-is-one-layer-not-every-plate.json')
    j = json.load(open(row, encoding='utf-8'))
    assert j['at'] == '1.2.2'
    assert j['areas'] == ilf.cave_rock_maps(ilf.MAPS, ilf.plan()), 'the maps of the cave rows: all of them changed in the measure'
