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


def maps_and_heights(block=(), cover=None):
    """This map: 4 x 4, cells x 0..3, z 0..3. Its neighbour to the west (direction 'left', offset 0): 4 x 4, ground at 4.0, the cells `block` blocked."""
    tiles = ['....'] * 4
    mine = dict(tiles=tiles, connections=[dict(map='west', direction='left', offset=0)], indoor=False, behaviors=[0] * 16, cells=[0] * 16)
    nb_tiles = [''.join('X' if (x, z) in block else '.' for x in range(4)) for z in range(4)]
    west = dict(tiles=nb_tiles, connections=[], indoor=False, behaviors=[0] * 16, cells=[0] * 16)
    h = dict(res=1, grid=[[4.0] * 4 for _ in range(4)])
    if cover is not None:
        h['cover'] = [[cover.get((x, z), 0.0) for x in range(4)] for z in range(4)]
    return mine, dict(mine=mine, west=west), dict(west=h)


def run(name, y, cell=(-1, 1), block=(), cover=None):
    mine, maps, heights = maps_and_heights(block, cover)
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


def test_the_same_slab_over_a_blocked_neighbour_cell_the_neighbour_does_not_cover_stays():
    # the neighbour's cell (3, 1) is blocked: in this map's frame, offset 0, 'left': x - 4 = -1
    assert run('cliff04_com_soil09_com', 6.5, block=[(3, 1)])
    assert run('cliff04_com_soil09_com', 6.5, block=[(3, 1)], cover={(3, 1): 0.4})


def test_the_same_slab_over_a_blocked_cell_the_neighbour_covers_itself_goes():
    assert run('cliff04_com_soil09_com', 6.5, block=[(3, 1)], cover={(3, 1): 0.5}) == []
    assert run('cliff04_com_soil09_com', 6.5, block=[(3, 1)], cover={(3, 1): 1.0}) == []


def test_a_piece_level_with_the_neighbours_ground_stays():
    assert run('grass01_com_soil01_com', 4.1)
    assert run('cliff04_com_soil09_com', 4.55)


def test_no_step_of_a_cut_block_is_left_over_a_walked_cell():
    """viridian-west-exit-lips (BUG-4395c9f6): a block past the edge was cut at 0.6 over the neighbour's ground and what lay under it stood as torn steps."""
    def after(block=(), cover=None, stub=4.4):
        mine, maps, heights = maps_and_heights(block, cover)
        level_of, walked = O.levels(mine, maps, heights), O.walked_past_edge(mine, maps)
        path = glb('grass01_com_soil01_com', square((-1, 1), stub) + square((-1, 1), 5.0))
        level_of = O.no_lips(level_of, walked, wet_rules.GroundAt([path]))
        wet_rules.cut_ground(path, level_of, which=imp.seam_cut_material)
        return sorted(round(t[0][1], 2) for t in read_tris(path) if t[0] != t[1])
    assert after() == [], 'the whole block over a walked cell'
    assert after(block=[(3, 1)], cover={(3, 1): 1.0}) == [4.4, 4.4], 'a blocked cell keeps what is within a step'
    assert after(stub=4.2) == [4.2, 4.2], 'level with the ground stays'


def test_a_deck_stays():
    assert run('bridge01_com', 6.5)


def test_a_tree_stays():
    assert run('tree002_newsha', 6.5)


def test_a_cave_or_a_neighbour_without_a_height_file_gives_no_level():
    mine, maps, heights = maps_and_heights()
    assert O.levels(mine, maps, {}) == {}
    mine['indoor'] = True
    assert O.levels(mine, maps, heights) == {}


def tree_file():
    """A trunk on the cell (-1, 0) (past the edge) and one on the cell (0, 0) (this map's own)."""
    import struct
    import standing_glb
    pos = [(-1.0, 6.0, 0.0), (-0.8, 6.0, 0.0), (-1.0, 8.0, 0.0), (-0.8, 6.0, 0.0), (-0.8, 8.0, 0.0), (-1.0, 8.0, 0.0),
           (0.0, 6.0, 0.0), (0.2, 6.0, 0.0), (0.0, 8.0, 0.0)]      # feet at y 6: over the level (4.6)
    pb = b''.join(struct.pack('<3f', *v) for v in pos)
    ib = struct.pack('<9I', *range(9))
    j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(name='g', mesh=0)],
             meshes=[dict(primitives=[dict(attributes=dict(POSITION=0), indices=1, material=0)])],
             materials=[dict(name='area02_tree2_tree_miki|stem01_com', extras=dict(lg=dict(shader='FieldObjectShader')))],
             accessors=[dict(bufferView=0, componentType=5126, count=len(pos), type='VEC3', min=[-1, 0, 0], max=[0.2, 2, 0]), dict(bufferView=1, componentType=5125, count=9, type='SCALAR')],
             bufferViews=[dict(buffer=0, byteOffset=0, byteLength=len(pb)), dict(buffer=0, byteOffset=len(pb), byteLength=36)], buffers=[dict(byteLength=len(pb) + len(ib))])
    g = standing_glb.Glb.__new__(standing_glb.Glb)
    g.j, g.bin, g.shader_of = j, bytearray(pb + ib), {}
    path = os.path.join(tempfile.mkdtemp(), 'scene.glb')
    g.save(path)
    return path


def test_a_tree_on_the_cut_ground_goes_and_one_rooted_on_its_own_maps_cell_stays():
    mine, maps, heights = maps_and_heights()
    level_of = O.levels(mine, maps, heights)
    path = tree_file()
    feet, _ = wet_rules.take_trees(path, level_of, lambda x, z: [], kinds=('tree', 'hedge', 'boulder'))      # the ground under it was cut: none drawn there
    assert feet == [(-1.0, 0.0)]      # the tree of cell (-1, 0) went; the one on cell (0, 0) is not in the levels
    import standing_glb
    got, places, _ = standing_glb.Glb(path).pieces(0, standing_glb.I4)
    assert [tuple(round(c, 3) for c in places[p['foot']]) for p in got] == [(0.0, 6.0, 0.0)]


def test_only_a_glb_is_read_by_the_pass():
    path = glb('wall', square((0, 0), 1.0))
    assert O.is_glb(path)
    bad = os.path.join(tempfile.mkdtemp(), 'x.glb')
    open(bad, 'wb').write(b'not a glb at all, a made-up file')
    assert not O.is_glb(bad)


def test_one_long_slab_over_cells_of_different_ground_is_judged_cell_by_cell():
    """route22-strip-left: Route 23's cliff sliver, 11 tiles long, lay over Route 22's cells that stand at 4.25 and at 5.5; its middle cell was the high one,
    so the whole sliver stayed and hung a metre over the low cells. Each part is judged by the level of the cell it lies over."""
    mine, maps, heights = maps_and_heights()
    heights['west']['grid'] = [[4.0, 4.0, 4.0, 9.0] for _ in range(4)]
    level_of = O.levels(mine, maps, heights)
    assert level_of[(-3, 1)] < 5.0 < level_of[(-2, 1)], level_of
    long_one = [((-3.4, 6.0, 1.0), (-0.6, 6.0, 0.6), (-0.6, 6.0, 1.4))]
    path = glb('cliff04_com_soil09_com', long_one)
    wet_rules.cut_ground(path, level_of, which=imp.seam_cut_material)
    left = [tri for tri in read_tris(path) if tri[0] != tri[1] and any(v[0] < -2.55 for v in tri)]
    assert left == [], 'the part over the low cell (x -3) goes: %s' % left
    kept = [tri for tri in read_tris(path) if tri[0] != tri[1]]
    assert kept and all(v[0] >= -2.55 - 1e-6 for tri in kept for v in tri), 'the part over the high cells stays'


# route6-under-saffron: a map the game draws beside this one but FireRed does not connect: everything of this map's past its edge that stands over its cells goes.
def test_a_map_drawn_but_not_connected_has_its_cells_cut_over_whatever_the_height():
    tiles = ['....'] * 4
    mine = dict(tiles=tiles, connections=[], indoor=False, behaviors=[0] * 16, cells=[0] * 16)
    other = dict(tiles=tiles, connections=[], indoor=False, behaviors=[0] * 16, cells=[0] * 16)
    # a lone pair of maps with no connection is drawn only through a third map that connects them both: b joins a (left) and c (right)
    a = dict(mine, connections=[dict(map='b', direction='right', offset=0)])
    b = dict(mine, connections=[dict(map='a', direction='left', offset=0), dict(map='c', direction='right', offset=0)])
    c = dict(other, connections=[dict(map='b', direction='left', offset=0)])
    maps = dict(a=a, b=b, c=c)
    lv = O.unconnected_levels(a, maps, 'a')
    assert lv and all(v == float('-inf') for v in lv.values())
    assert (8, 1) in lv and (4, 1) not in lv, 'c lies at x 8..11 in a frame; b (connected) is not in this set'
    low = glb('rock01_com_grass01_com', square((9, 1), 0.2))        # 0.2 above c's cell: far under the 0.6 of a connected map's test: still goes
    near = glb('rock01_com_grass01_com', square((6, 1), 0.2))       # over b's cell (connected, not this rule's): stays
    wet_rules.cut_ground(low, lv, which=lambda own: True)
    wet_rules.cut_ground(near, lv, which=lambda own: True)
    assert [t for t in read_tris(low) if t[0] != t[1]] == []
    assert len([t for t in read_tris(near) if t[0] != t[1]]) == 2


def test_a_not_connected_maps_water_cells_are_not_cut():
    a = dict(tiles=['....'] * 4, connections=[dict(map='b', direction='right', offset=0)], indoor=False)
    b = dict(tiles=['....'] * 4, connections=[dict(map='a', direction='left', offset=0), dict(map='c', direction='right', offset=0)], indoor=False)
    c = dict(tiles=['WW..'] * 4, connections=[dict(map='b', direction='left', offset=0)], indoor=False)
    lv = O.unconnected_levels(a, dict(a=a, b=b, c=c), 'a')
    assert (8, 1) not in lv and (9, 1) not in lv and (10, 1) in lv and (11, 1) in lv, sorted(lv)


# sea-past-edge: Route 19's own sea sheet (a Let's Go water sheet that runs 17 tiles past the map's north edge) lay over Fuchsia's plaza: a see-through blue sheet over the
# path. The border pass cut only ground and rock of a CONNECTED neighbour, by a height test that compares two maps' own frames; a water sheet is cut over every cell the
# neighbour draws itself, whatever the height.
def sea_glb(tris, kind=gf2glb.KIND_WATER, name='sea_com'):
    path = glb(name, tris)
    g = open(path, 'rb').read()
    import json
    import struct
    n = struct.unpack('<I', g[12:16])[0]
    j = json.loads(g[20:20 + n])
    j['materials'][0]['extras'] = dict(lg=dict(kind=kind))
    body = json.dumps(j).encode()
    body += b' ' * (-len(body) % 4)
    rest = g[20 + n:]
    out = b'glTF' + struct.pack('<II', 2, 12 + 8 + len(body) + len(rest)) + struct.pack('<II', len(body), 0x4E4F534A) + body + rest
    open(path, 'wb').write(out)
    return path


def live(path):
    return [t for t in read_tris(path) if t[0] != t[1]]


def test_a_water_sheet_past_the_edge_over_a_walked_neighbour_cell_goes_whatever_its_height():
    mine, maps, heights = maps_and_heights()
    lv = O.levels(mine, maps, heights)
    low = sea_glb(square((-1, 1), -0.5))         # far under the neighbour's ground (4.0): the height test of a ground piece would keep it
    assert wet_rules.cut_water_over([low], lv) >= 1
    assert live(low) == []


def test_a_water_sheet_over_a_blocked_cell_the_neighbour_does_not_draw_stays_and_so_does_a_sheet_on_the_maps_own_cells():
    mine, maps, heights = maps_and_heights(block=[(3, 1)])
    lv = O.levels(mine, maps, heights)
    over_blocked = sea_glb(square((-1, 1), -0.5))
    own = sea_glb(square((1, 1), -0.5))
    wet_rules.cut_water_over([over_blocked, own], lv)
    assert len(live(over_blocked)) == 2 and len(live(own)) == 2


def test_a_rock_named_for_the_sea_and_the_ground_are_not_taken_by_the_water_cut():
    mine, maps, heights = maps_and_heights()
    lv = O.levels(mine, maps, heights)
    rock = sea_glb(square((-1, 1), -0.5), kind=gf2glb.KIND_GROUND, name='rock01_com_grass01_com')
    wet_rules.cut_water_over([rock], lv)
    assert len(live(rock)) == 2
