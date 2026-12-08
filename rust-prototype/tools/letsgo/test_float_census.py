import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import float_census  # noqa: E402
import gf2glb  # noqa: E402

TRUNK = 'area02_tree2_tree_miki|stem01_com'       # Route 1's trunk (FieldObjectShader) and crown (FieldTreeShader05)
CROWN = 'tree002_newsha|tree20_01_com__tree20_02_com__tree'
SHADER = {TRUNK: 'FieldObjectShader', CROWN: 'FieldTreeShader05'}


def test_a_tree_stands_on_its_trunk_and_the_crown_is_not_read():
    trunk = [(TRUNK, ((2.0, 0.5, 3.0), (2.2, 0.5, 3.0), (2.0, 2.0, 3.0))), (TRUNK, ((2.2, 0.5, 3.0), (2.2, 2.0, 3.0), (2.0, 2.0, 3.0)))]
    crown = [(CROWN, ((1.5, 0.1, 2.5), (2.5, 0.1, 2.5), (2.0, 3.0, 3.5)))]      # a card hanging lower than the trunk's foot
    got = float_census.pieces_of(trunk + crown, SHADER)
    assert got == [('tree', (2.0, 0.5, 3.0))], 'the lowest trunk vertex, of the two lowest the one of least x'
    # In a node with no trunk, a tree drawn by its crown shader alone stands on its own lowest vertex.
    assert float_census.pieces_of(crown, SHADER) == [('tree', (1.5, 0.1, 2.5))]


def test_on_firered_ground_the_foot_is_the_grids_height_to_the_last_bit():
    scale = 0.01
    ground = lambda x, z: 0.5 * x                                       # a grid that rises along x
    on = ('tree', 'on', (2.0, scale * float_census.f32(1.0 / scale), 3.0))        # as the importer writes it (32-bit model units)
    up = ('tree', 'up', (4.0, 2.5, 1.0))
    by_a_bit = ('hedge', 'by a bit', (6.0, scale * float_census.f32(3.0 / scale) + 1e-9, 1.0))
    got = float_census.on_firered_ground([on, up, by_a_bit], ground, scale)
    assert [n for _, n, _, _ in got] == ['up', 'by a bit'], got
    assert round(got[0][3], 6) == 0.5


def quad(x0, z0, x1, z1, y):
    """Two ground triangles over a rectangle at height y."""
    return [((x0, y, z0), (x1, y, z0), (x1, y, z1)), ((x0, y, z0), (x1, y, z1), (x0, y, z1))]


def test_on_the_models_ground_a_foot_above_the_highest_ground_floats_and_one_in_it_stands():
    # Pallet's case: a lawn at 0.0 with a bank at 0.5; the grid says 0.0 there, the scene draws both.
    ground = float_census.SceneGround(quad(0, 0, 8, 8, 0.0) + quad(2, 2, 4, 4, 0.5), grid=lambda x, z: 0.0)
    good = ('tree', 'on the bank', (3.0, 0.5, 3.0))
    sunk = ('tree', 'sunk as Let\'s Go has it', (5.0, -0.1, 5.0))
    bad = ('tree', 'in the air', (6.0, 0.7, 6.0))
    got = float_census.above_ground([good, sunk, bad], ground.at)
    assert [(n, round(g, 3)) for _, n, _, g in got] == [('in the air', 0.7)], got
    # Past the scene's ground the height grid is read.
    assert float_census.above_ground([('tree', 'far', (20.0, 0.0, 20.0))], ground.at) == []


def test_only_the_feet_on_the_map_are_read():
    pieces = [('tree', 'a', (1.0, 0.0, 1.0)), ('tree', 'b', (30.0, 0.0, 1.0)), ('tree', 'c', (-0.5, 0.0, 19.4))]
    assert [n for _, n, _ in float_census.inside(pieces, 24, 20)] == ['a', 'c'], 'b is past the map (24 wide)'


def test_the_importer_sets_each_foot_on_the_ground_and_the_crown_moves_with_its_trunk():
    # One mesh as gf2glb reads it: two trunks (each split at a seam into two parts that share a place), two crown cards, a shadow.
    mats = [dict(name='area02_tree2_tree_miki', shader='FieldObjectShader'), dict(name='tree002_newsha', shader='FieldTreeShader05'),
            dict(name='area02_tree2_shadow1', shader='FieldShadowOnlyShader')]
    pos = [(0.0, 10.0, 0.0), (1.0, 10.0, 0.0), (0.0, 50.0, 0.0),             # trunk A, part 1 (foot at y 10, x 0)
           (1.0, 10.0, 0.0), (1.0, 50.0, 0.0), (0.0, 50.0, 0.0),             # trunk A, part 2 (shares two places with part 1)
           (100.0, 30.0, 0.0), (101.0, 30.0, 0.0), (100.0, 70.0, 0.0),       # trunk B
           (-20.0, 5.0, 0.0), (20.0, 5.0, 0.0), (0.0, 90.0, 0.0),            # crown card over A, hanging below A's foot
           (90.0, 40.0, 0.0), (110.0, 40.0, 0.0), (100.0, 95.0, 0.0),        # crown card over B
           (-30.0, 0.0, 0.0), (30.0, 0.0, 0.0), (0.0, 0.0, 30.0)]            # A's shadow (not drawn)
    mesh = dict(polys=[dict(material=0, faces=[0, 1, 2, 3, 4, 5, 6, 7, 8]), dict(material=1, faces=[9, 10, 11, 12, 13, 14]),
                       dict(material=2, faces=[15, 16, 17])])
    comps = gf2glb.components(len(pos), [p['faces'] for p in mesh['polys']])
    stand = lambda x, z: 0.25 * x + 7.0                  # the ground the game draws (model units)
    dy, exact = gf2glb.standing_seats(dict(materials=mats), mesh, pos, comps, stand)
    owner = {v: ci for ci, comp in enumerate(comps) for v in comp}
    assert exact[0] == 7.0 and exact[1] == 7.0 and exact[3] == 7.0, 'trunk A\'s lowest vertices on the ground at its foot (x 0)'
    assert dy[owner[0]] == dy[owner[3]] == -3.0, 'both parts of trunk A move as one'
    assert dy[owner[6]] == 25.0 + 7.0 - 30.0 and exact[6] == 32.0
    assert dy[owner[9]] == dy[owner[0]] and dy[owner[12]] == dy[owner[6]], 'each crown card moves with the trunk under it'
    assert owner[15] not in dy, 'the shadow is no standing piece'
