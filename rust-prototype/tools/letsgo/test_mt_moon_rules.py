"""Mt. Moon's cave rules (design 0.12.0 MC-2 to MC-5) on made-up maps and parts: no game file needed.
usage: python test_mt_moon_rules.py   (or pytest)
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import scenery_kinds  # noqa: E402
import world_fit  # noqa: E402

LEDGE_S = 0x3b      # jumped to the south: high side north (z - 1), low side south (z + 1)


def made_map(rows, ledge=LEDGE_S, **kw):
    w = len(rows[0])
    beh = [ledge if ch == 'L' else 0 for row in rows for ch in row]
    return dict(dict(id='m', tiles=rows, cells=[0] * (w * len(rows)), behaviors=beh, warps=[], connections=[], props=[]), **kw)


def part(kind, centre, mats=('x',), path='', low=0.0, key=None, size=0.3):
    x, z = centre
    tri = ((x - size, low, z - size), (x + size, low + 1.0, z), (x, low + 1.0, z + size))
    return dict(kind=kind, key=key or (0, int(x * 100 + z * 7)), centre=centre, bbox=(x - size, x + size, z - size, z + size),
                tris=[(m, tri) for m in mats], low=low, path=path)


def test_the_kinds_of_a_cave_floors_materials():
    k = scenery_kinds.kind
    assert k('ladder001_r023d01') == 'ladder' and 'ladder' not in scenery_kinds.STANDING
    assert k('bm_comlight01_01') == 'walk' and scenery_kinds.is_walk('bm_comlight01_01')       # MC-5
    assert k('lamp01_town02_area02_00') == 'prop' and k('roadbench01') == 'prop'              # props stay props
    assert k('bm_signboard02_01') == 'sign' and k('bldg_pc_window01_com') == 'building'


def test_a_signs_glass_goes_with_its_sign():
    # MC-4: a part under a signboard node is the sign's whatever its material; a building part elsewhere is not.
    glass = part('x', (3, 3), ('bldg_pc_window01_com',), path='r004d0101_00/r004d0101_00_signboard_keiziban/r004d0101_00_signboard_keiziban_glass')
    assert scenery_kinds.is_sign_node(glass['path']) and area_rules.part_kind(glass, True) == 'sign'
    assert world_fit.is_sign(dict(mats=['bldg_pc_window01_com'], path=glass['path']), True)
    assert not world_fit.is_sign(dict(mats=['bldg_pc_window01_com'], path=glass['path']))     # outdoors as released (MC-8)
    assert area_rules.part_kind(glass, False) == 'building'
    window = part('x', (3, 3), ('bldg_pc_window01_com',), path='town/pc_house/window')
    assert area_rules.part_kind(window, False) == 'building'
    assert not world_fit.is_sign(dict(mats=['bldg_pc_window01_com'], path='town/pc_house/window'))


def test_a_ladder_part_is_a_ladder_not_a_wall():
    lad = part('x', (3, 3), ('ladder001_r023d01',))
    assert area_rules.part_kind(lad, True) == 'ladder'
    assert area_rules.part_kind(part('x', (3, 3), ('rockmask03_r004d01',)), True) == 'wall'


def test_a_closed_ledge_is_wall_in_a_cave_and_an_open_one_is_a_ledge():
    # Wall-top decoration: ledge cells with blocked cells above and below (B2F's 66).
    closed = made_map(['XXXXX', 'XLLLX', 'XXXXX'])
    assert area_rules.closed_ledges(closed) == {(1, 1), (2, 1), (3, 1)}
    fm, got = area_rules.with_closed_ledges_as_wall(closed)
    assert got == {(1, 1), (2, 1), (3, 1)} and fm['tiles'] == ['XXXXX', 'XXXXX', 'XXXXX'] and closed['tiles'][1] == 'XLLLX'
    # A ledge one can jump (open floor on its high or low side) is a ledge, in a cave too.
    openl = made_map(['.....', '..L..', '.....'])
    assert area_rules.closed_ledges(openl) == set()
    one_side = made_map(['XXXXX', '..L..', 'XXXXX'], ledge=0x3a)    # jumped north: open to the west/east is no side of it
    assert area_rules.closed_ledges(one_side) == {(2, 1)}
    low_open = made_map(['XXXXX', 'XXLXX', 'XX.XX'])
    assert area_rules.closed_ledges(low_open) == set()
    nothing, none = area_rules.with_closed_ledges_as_wall(openl)
    assert nothing is openl and none == set()


def test_a_ladder_on_a_warp_moves_onto_it_and_any_other_is_taken_away():
    ladders = [dict(centre=(5.2, 6.1)), dict(centre=(20.0, 3.0)), dict(centre=(5.9, 6.0))]
    warps = [((5, 6), 'mt_moon_b1f'), ((12, 12), 'mt_moon_b2f')]
    moves, bare = area_rules.ladder_moves(ladders, warps)
    assert set(moves) == {0} and moves[0][0] == (5, 6)                     # nearest to the warp wins, one to one
    dx, dz = moves[0][1]
    assert abs(dx - (5 - 5.2)) < 1e-9 and abs(dz - (6 - 6.1)) < 1e-9
    assert bare == [(12, 12)]                                                  # a warp with no ladder is a finding
    # Farther than a cell: not its ladder.
    assert area_rules.ladder_moves([dict(centre=(7.0, 6.0))], warps[:1])[0] == {}


def test_cull_takes_a_ladder_unless_it_was_kept():
    fm = made_map(['.....'] * 3)
    a = part('ladder', (1, 1), ('ladder001_r023d01',), key=(0, 1))
    b = part('ladder', (3, 1), ('ladder001_r023d01',), key=(0, 2))
    gone, kept, n = area_rules.cull([a, b], fm, lambda x, z: 0.0, keep={(0, 1)})
    assert gone == {(0, 2)} and n == 1



def test_an_up_facing_rock_triangle_is_a_caves_floor_and_a_steep_one_is_wall():
    import terrain
    flat = ((0, 0, 0), (1, 0, 0), (0, 0, 1))
    steep = ((0, 0, 0), (1, 0, 0), (0, 1, 0))
    assert terrain.tri_normal_y(flat) > 0.99 and terrain.tri_normal_y(steep) < 0.01
    cliff = 'cliff001_01_r004d01_grd002_01'
    assert scenery_kinds.is_floor_face(cliff, 0.9, True) and not scenery_kinds.is_floor_face(cliff, 0.3, True)
    assert scenery_kinds.is_floor_face(cliff, 0.0, False)                # outdoors rock is ground by kind, as released
    assert scenery_kinds.is_ground(cliff, False) and scenery_kinds.is_floor_face('greenblend01_com', 0.0, True)


def test_a_cave_leaves_no_game_ground_over_cells_one_cannot_stand_on():
    holes = [[True, True, True, True], [True, False, True, True]]       # res 2: cells 0 and 1 side by side
    kept = area_rules.cave_holes(holes, 2, lambda x, z: x == 0)         # only cell 0 is walkable
    assert kept == [[True, True, False, False], [True, False, False, False]]
    assert area_rules.cave_holes(holes, 2, lambda x, z: False) == [[False] * 4, [False] * 4]


def test_a_light_card_is_blended_and_a_rock_edge_card_left_out():
    import gf2glb
    assert scenery_kinds.is_soft_card('bm_comlight01_01') and not scenery_kinds.is_soft_card('bm_rock01')
    g = gf2glb.GLB()
    g.material('a', None, False, True, None, None, 0.5, True)
    g.material('b', None, True, True)
    assert g.j['materials'][0]['alphaMode'] == 'BLEND' and g.j['materials'][1]['alphaMode'] == 'MASK'
    assert gf2glb.is_edge_card(dict(shader='FieldGrassShader02', values=dict(BlendMode=5)))
    assert gf2glb.is_edge_card(dict(shader='FieldGrassShader02', switches=dict(DiscardEnable=True), values=dict(BlendMode=0, UVSet01=1)))
    assert not gf2glb.is_edge_card(dict(shader='FieldGrassShader01', values=dict(BlendMode=0)))


if __name__ == '__main__':
    for name, f in list(globals().items()):
        if name.startswith('test_'):
            f()
    print('ok')
