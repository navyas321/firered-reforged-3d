"""route22-slabs: a ground or rock piece of a map that lies past its edge over a cell the neighbour walks on, more than 0.6 above its ground there, goes."""
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb
import over_neighbour as O
import wet_rules
import import_letsgo_field as imp
from test_cut_over_cells import read_tris


def glb(name, tris):
    g = gf2glb.GLB()
    g.j['materials'].append(dict(name=name))
    g.j['nodes'] += [dict(name='letsgo_root', translation=[0, 0, 0], scale=[1, 1, 1], children=[1]), dict(name='part', mesh=0)]
    pos, uv, nor, idx = [], [], [], []
    for tri in tris:
        for v in tri:
            idx.append(len(pos))
            pos.append(v)
            uv.append((v[0], v[1]))
            nor.append((0.0, 1.0, 0.0))
    g.j['meshes'].append(dict(name='part', primitives=[dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc(nor, 'VEC3'), TEXCOORD_0=g.acc(uv, 'VEC2')),
                                                               indices=g.acc(idx, 'SCALAR', 5125, 34963), material=0)]))
    g.j['scenes'][0]['nodes'] = [0]
    for k in ('textures', 'images'):
        if not g.j[k]:
            del g.j[k]
    path = os.path.join(tempfile.mkdtemp(), 'scene.glb')
    g.save(path)
    return path


def square(cell, y):
    """Two triangles over the whole of one cell at height y."""
    x, z = cell
    a, b, c, d = (x - .5, y, z - .5), (x + .5, y, z - .5), (x + .5, y, z + .5), (x - .5, y, z + .5)
    return [(a, b, c), (a, c, d)]


def maps_and_heights(block=()):
    """This map: 4 x 4, cells x 0..3, z 0..3. Its neighbour to the west (direction 'left', offset 0): 4 x 4, ground at 4.0, the cells `block` blocked."""
    tiles = ['....'] * 4
    mine = dict(tiles=tiles, connections=[dict(map='west', direction='left', offset=0)], indoor=False, behaviors=[0] * 16, cells=[0] * 16)
    nb_tiles = [''.join('X' if (x, z) in block else '.' for x in range(4)) for z in range(4)]
    west = dict(tiles=nb_tiles, connections=[], indoor=False, behaviors=[0] * 16, cells=[0] * 16)
    h = dict(res=1, grid=[[4.0] * 4 for _ in range(4)])
    return mine, dict(mine=mine, west=west), dict(west=h)


def run(name, y, cell=(-1, 1), block=()):
    mine, maps, heights = maps_and_heights(block)
    level_of = O.levels(mine, maps, heights)
    path = glb(name, square(cell, y))
    wet_rules.cut_ground(path, level_of, which=imp.seam_cut_material)
    return [tri for tri in read_tris(path) if abs(sum(v[0] for v in tri)) + abs(sum(v[2] for v in tri)) > 1e-9 and tri[0] != tri[1]]


def test_the_levels_are_the_neighbours_walked_cells_past_the_edge():
    mine, maps, heights = maps_and_heights(block=[(3, 0)])
    lv = O.levels(mine, maps, heights)
    assert all(x < 0 for x, z in lv) and len(lv) == 15      # 16 cells, one blocked
    assert all(abs(v - 4.6) < 1e-6 for v in lv.values())


def test_a_cliff_slab_over_a_walked_neighbour_cell_goes():
    assert run('cliff04_com_soil09_com', 6.5) == []


def test_the_same_slab_over_a_blocked_neighbour_cell_stays():
    # the neighbour's cell (3, 1) is blocked: in this map's frame, offset 0, 'left': x - 4 = -1
    assert run('cliff04_com_soil09_com', 6.5, block=[(3, 1)])


def test_a_piece_level_with_the_neighbours_ground_stays():
    assert run('grass01_com_soil01_com', 4.1)
    assert run('cliff04_com_soil09_com', 4.55)


def test_a_deck_stays():
    assert run('bridge01_com', 6.5)


def test_a_tree_stays():
    assert run('tree002_newsha', 6.5)


def test_a_cave_or_a_neighbour_without_a_height_file_gives_no_level():
    mine, maps, heights = maps_and_heights()
    assert O.levels(mine, maps, {}) == {}
    mine['indoor'] = True
    assert O.levels(mine, maps, heights) == {}
