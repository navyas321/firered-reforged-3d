"""Batch 6 beside FireRed, L3 L5 L8 L9: a small rock or prop stands only where FireRed has a thing of its kind.
usage: python -m pytest test_loose_things.py"""
import gf2glb
import loose_things
import world_fit

FM = dict(tiles=['....X', 'XXXXX'], cells=[1, 1, 1, 1, 5, 9, 1, 1, 1, 1], fence_metatiles=[9])
FREE = loose_things.free_cells(FM)


def _box(x0, x1, z0, z1, top):
    return [(x0, 0.0, z0), (x1, top, z0), (x1, top, z1)]


def test_the_free_cells_are_the_walked_ones_and_the_fences():
    assert FREE == {(0, 0), (1, 0), (2, 0), (3, 0), (0, 1)}


def test_a_rock_on_open_ground_goes_and_one_on_a_blocked_cell_a_patch_and_a_cliff_stay():
    pos = _box(0.8, 1.2, -0.2, 0.2, 1.0) + _box(3.8, 4.2, -0.2, 0.2, 1.0) + _box(1.8, 2.2, -0.2, 0.2, 0.1) + _box(-0.4, 3.4, -0.2, 0.2, 1.0)
    gone = loose_things.loose(pos, list(range(12)), FREE)
    assert gone == {0}


def test_the_file_loses_the_loose_rock_and_keeps_the_rest(tmp_path):
    g = gf2glb.GLB()
    g.j['materials'].append(dict(name='rock01_com'))
    pos = _box(80.0, 120.0, -20.0, 20.0, 100.0) + _box(380.0, 420.0, -20.0, 20.0, 100.0)
    g.j['nodes'] += [dict(name='letsgo_root', scale=[0.01, 0.01, 0.01], children=[1]), dict(name='rock', mesh=0)]
    g.j['meshes'].append(dict(name='rock', primitives=[dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True)), indices=g.acc(list(range(6)), 'SCALAR', 5125, 34963), material=0)]))
    g.j['scenes'][0]['nodes'] = [0]
    for k in ('textures', 'images'):
        if not g.j[k]:
            del g.j[k]
    path = str(tmp_path / 's.glb')
    g.save(path)
    assert loose_things.drop_file(path, FREE) == 1
    assert loose_things.drop_file(path, FREE) == 0, 'twice is once'


def test_a_building_on_firereds_trees_alone_is_a_stray_and_one_that_reaches_a_houses_cell_stays():
    fm = dict(tiles=['XXXXXXXXXX'], cells=[20] * 10, tree_metatiles=[20], props=[dict(kind='house', at=(8, 0), size=(2, 1))])
    plants = loose_things.plant_cells(fm)
    assert plants == {(x, 0) for x in range(8)}
    wall = lambda x0, x1: ((x0, 0.0, -0.4), (x1, 3.0, 0.4))
    # a slab of two touching pieces over trees alone; a house whose one end reaches over the trees beside it
    pieces = [wall(0.6, 1.5), wall(1.5, 2.4), wall(5.6, 7.4), wall(7.4, 9.4)]
    assert loose_things.strays(pieces, plants) == {0, 1}
    assert loose_things.strays(pieces, set()) == set()


def test_a_low_strip_of_rocks_along_open_ground_goes_and_a_lamp_of_separate_parts_goes_whole():
    free = {(x, 0) for x in range(8)}
    assert loose_things.loose(_box(-0.4, 6.4, -0.2, 0.2, 0.5), list(range(3)), free) == {0}      # (Safari Zone Center's line of mossy rocks)
    # a lamp: a foot and a head that share no point, each under the height a piece stands at
    pos = _box(1.9, 2.1, -0.1, 0.1, 0.2) + [(x, y + 2.0, z) for x, y, z in _box(1.9, 2.1, -0.1, 0.1, 0.2)]
    assert loose_things.loose(pos, list(range(6)), free) == set()
    assert loose_things.loose(pos, list(range(6)), free, whole=True) == {0, 3}


def test_a_wall_takes_its_vines_with_it(tmp_path):
    """BUG-c14b1eaf (loose leaves by Cinnabar's Center): the vine of a brick wall is its own mesh beside the brick; where the brick is gone the leaves go too."""
    g = gf2glb.GLB()
    g.j['materials'] += [dict(name='brick01_area02'), dict(name='tree01_01_area02')]
    def mesh(tris, mat):
        pos = [v for t in tris for v in t]
        g.j['meshes'].append(dict(name='m', primitives=[dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True)), indices=g.acc(list(range(len(pos))), 'SCALAR', 5125, 34963), material=mat)]))
        return len(g.j['meshes']) - 1
    brick, vine = mesh([_box(0.0, 0.4, -0.2, 0.2, 0.9)], 0), mesh([_box(0.0, 0.4, -0.2, 0.2, 1.0), _box(6.0, 6.4, -0.2, 0.2, 1.0)], 1)
    g.j['nodes'] += [dict(name='wall', children=[1, 2]), dict(name='brick', mesh=brick), dict(name='vine', mesh=vine)]
    g.j['scenes'][0]['nodes'] = [0]
    for k in ('textures', 'images'):
        if not g.j[k]:
            del g.j[k]
    path = str(tmp_path / 's.glb')
    g.save(path)
    pairs = loose_things.vine_pairs(path)
    assert loose_things.vines_file(path, pairs) == 1
    left = [v[0] for _, m, t in world_fit.glb_triangles(path, materials=True) if 'tree' in str(m) for v in t]
    assert left and max(left) < 1.0
