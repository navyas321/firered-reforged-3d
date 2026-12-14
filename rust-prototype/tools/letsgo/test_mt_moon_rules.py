"""Mt. Moon's cave rules (design 0.12.0 MC-2 to MC-5) on made-up maps and parts: no game file needed.
usage: python test_mt_moon_rules.py   (or pytest)
"""
import os
import sys
import pytest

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


def test_a_warp_is_paired_with_the_one_ladder_on_or_within_one_cell_of_it_and_the_ladder_stands_on_its_cell():
    """MC-3 under D-899: no distance score. A warp takes the one ladder whose foot cell is on or within one cell of it (corners too) and the ladder ends ON the
    warp's cell; none or two within one cell: the warp is not pairable, logged and skipped; the ladder taken for no warp is left to the caller (taken away)."""
    warps = [((5, 6), 'mt_moon_b1f'), ((12, 12), 'mt_moon_b2f')]
    lines = []
    # Feet on binary-exact numbers, so each move is an exact value: (5.25, 6.125) -> (5, 6); (12.75, 12.75) is in cell (13, 13), a corner of the warp (12, 12).
    ladders = [dict(centre=(5.25, 6.125)), dict(centre=(20.0, 3.0)), dict(centre=(12.75, 12.75))]
    moves, bare = area_rules.ladder_moves(ladders, warps, lines.append)
    # The ladder at (20, 3) is the one out.
    assert bare == [] and lines == [] and moves == {0: ((5, 6), (-0.25, -0.125)), 2: ((12, 12), (-0.75, -0.75))}
    # Two cells off is not near: the warp is not pairable, however alone the ladder is, and it is logged.
    lines = []
    far, bare = area_rules.ladder_moves([dict(centre=(8.0, 6.0))], warps[:1], lines.append)
    assert far == {} and bare == [(5, 6)]
    assert lines == ["ladder pairing: warp [5, 6] to mt_moon_b1f is not pairable: 0 Let's Go ladders on or within one cell (D-899), skipped"]
    # Two ladders within one cell of one warp: not pairable, neither is moved.
    lines = []
    two, bare = area_rules.ladder_moves([dict(centre=(5.25, 6.125)), dict(centre=(4.0, 5.0))], warps[:1], lines.append)
    assert two == {} and bare == [(5, 6)]
    assert lines == ["ladder pairing: warp [5, 6] to mt_moon_b1f is not pairable: 2 Let's Go ladders on or within one cell (D-899), skipped"]
    # The nearer of two is no winner: no score. One ladder 0.125 and one 0.875 off the warp are still two.
    lines = []
    near_far, bare = area_rules.ladder_moves([dict(centre=(5.125, 6.0)), dict(centre=(5.875, 6.0))], warps[:1], lines.append)
    assert near_far == {} and bare == [(5, 6)]
    assert lines == ["ladder pairing: warp [5, 6] to mt_moon_b1f is not pairable: 2 Let's Go ladders on or within one cell (D-899), skipped"]
    # One ladder that is the only one near two warps cannot stand on both and D-899 does not say which: the import stops by name.
    lines = []
    with pytest.raises(area_rules.LadderPairingError) as stop:
        area_rules.ladder_moves([dict(centre=(6.0, 6.0))], [((5, 6), 'a'), ((7, 6), 'b')], lines.append)
    assert str(stop.value) == ("ladder pairing: warp [5, 6] to a: its one ladder [6, 6] is also the only ladder within one cell of 2 warps; "
                               "D-899 does not say which warp it stands on")
    # More warps than ladders: the warp with no ladder is a finding.
    lines = []
    one, bare = area_rules.ladder_moves([dict(centre=(5.25, 6.125))], warps, lines.append)
    assert one == {0: ((5, 6), (-0.25, -0.125))} and bare == [(12, 12)]
    assert lines == ["ladder pairing: warp [12, 12] to mt_moon_b2f is not pairable: 0 Let's Go ladders on or within one cell (D-899), skipped"]


def test_the_holes_of_let_s_go_s_ground_are_found_by_their_runs():
    """hole_anchors: one anchor per connected run of missing ground samples, in the middle of the run."""
    res = 4
    holes = [[False] * 40 for _ in range(40)]
    for j in range(22, 26):
        for i in range(18, 22):
            holes[j][i] = True
    holes[2][2] = True
    anchors = area_rules.hole_anchors(holes, res)
    assert len(anchors) == 2
    (hx, hz, n) = max(anchors, key=lambda a: a[2])
    assert n == 16
    assert abs(hx - (sum((i + 0.5) / res - 0.5 for i in range(18, 22)) / 4)) < 1e-9 and abs(hz - (sum((j + 0.5) / res - 0.5 for j in range(22, 26)) / 4)) < 1e-9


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

# --- Mt. Moon B2F (MC-10 to MC-12): a floor of several levels ---------------------------------------------------------------------------

STAIRS = 0x2A
NORTH_WALL = 0x32      # MB_IMPASSABLE_NORTH


def floor_grid(fm, height, res=4):
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    return [[height((i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5) for i in range(w * res)] for j in range(h * res)]


def test_one_way_walls_are_read_from_the_behaviours_of_a_terraced_map_only():
    import import_letsgo_field as imp
    beh = [0] * 12
    beh[6] = NORTH_WALL
    fm = made_map(['....', '....', '....'], behaviors=beh, id='mt_moon_b2f')
    assert imp.no_step_pairs(fm) == {frozenset(((2, 1), (2, 0)))}
    assert imp.no_step_pairs(dict(fm, id='route1')) == set()       # no other map's file changes (MC-8)
    assert imp.no_step_pairs(dict(tiles=['..'], id='mt_moon_b2f')) == set()


def test_levelling_never_joins_two_cells_a_one_way_wall_stands_between():
    import import_letsgo_field as imp
    import terrain
    beh = [0, 0, 0, NORTH_WALL, NORTH_WALL, NORTH_WALL]
    fm = made_map(['...', '...'], behaviors=beh, id='mt_moon_b2f')
    grid = floor_grid(fm, lambda x, z: 1.0 if z < 0.5 else 0.0)
    before = [row[:] for row in grid]
    assert imp.riser_pairs(fm, grid, 4) == []
    imp.level_walkable(fm, grid, 4, log=lambda *_: None)
    assert grid == before and terrain.sample(4, grid, 1, 0) == 1.0 and terrain.sample(4, grid, 1, 1) == 0.0


def test_a_wall_foot_cell_on_a_rock_crest_takes_the_level_of_the_open_cells():
    import import_letsgo_field as imp
    import terrain
    fm = made_map(['XXXXXXX', 'X......', 'X......', 'X......', 'XXXXXXX'], id='mt_moon_b2f')
    grid = floor_grid(fm, lambda x, z: 1.5 if x < 1.5 else 1.0)       # column 1 stands on the crest of the rock beside it
    # only a cell with an open cell to take a level from is snapped: (1, 2) joins (2, 2), which touches no wall
    assert imp.snap_wall_foot(fm, grid, 4, log=lambda *_: None) == 1
    assert terrain.sample(4, grid, 1, 2) == 1.0 and terrain.sample(4, grid, 1, 1) == 1.5


def test_a_bent_floor_vertex_lands_on_the_walking_height_and_a_wall_vertex_follows():
    import gf2glb
    pos = [(0.0, 1.0, 0.0), (1.0, 2.0, 0.0), (2.0, 2.0, 0.0)]
    fn = lambda x, z, y, floor: 0.5 if floor else y - 0.25
    out = gf2glb.bent_positions(pos, [0, 0, 1], {0: 0.0, 1: 0.5}, {0}, fn, floor_v={0})
    assert out[0] == (0.0, 0.5, 0.0) and out[1] == (1.0, 1.75, 0.0)       # bent: the floor vertex on the height, the wall one moved
    assert out[2] == (2.0, 2.5, 0.0)                                      # a part not bent is only moved by its own dy


def test_the_walking_height_of_a_terraced_floor_is_a_ramp_between_cell_centres():
    import import_letsgo_field as imp
    import terrain
    fm = made_map(['XXXX', 'X..X', 'XXXX'], id='mt_moon_b2f')
    grid = floor_grid(fm, lambda x, z: 2.0 if x < 1.5 else 1.0)
    height, weight, node, foot = imp.terrace_ground(fm, grid, 4)
    assert set(node) == {(1, 1), (2, 1)}
    assert abs(height(1.0, 1.0) - terrain.sample(4, grid, 1, 1)) < 1e-6 and abs(height(1.5, 1.0) - 1.5) < 0.3
    assert weight(1.5, 1.0) == 1.0 and weight(1.0, 0.0) < 1.0 and weight(1.0, -1.0) == 0.0
    # a point over the wall takes the floor's change from the nearest floor sample of a cell one walks on (receipts 12-06 #6)
    assert foot(1.2, 0.2) == (1.2, 0.625) and foot(0.2, 1.0) == (0.625, 1.0) and foot(3.5, 3.5) is None


def test_the_walking_height_never_ramps_across_a_one_way_wall():
    # receipts 12-06 #6: Mt. Moon B2F's row 14 is a one-way wall above row 13, a level lower: the rim keeps its level up to the cell's edge
    import import_letsgo_field as imp
    import terrain
    beh = [0] * 4 + [NORTH_WALL] * 4
    fm = made_map(['....', '....'], behaviors=beh, id='mt_moon_b2f')
    grid = floor_grid(fm, lambda x, z: 0.0 if z < 0.5 else 1.0)
    height, _, _, _ = imp.terrace_ground(fm, grid, 4)
    assert height(1.5, 0.6) == terrain.sample(4, grid, 1, 1) and height(1.5, 0.4) == terrain.sample(4, grid, 1, 0)
    # where FireRed lets one step, the drop between the centres stays a ramp
    flat = made_map(['....', '....'], id='mt_moon_b2f')
    height, _, _, _ = imp.terrace_ground(flat, grid, 4)
    assert 0.0 < height(1.5, 0.6) < 1.0

def test_a_warp_on_a_ladder_cell_keeps_its_ladder_wherever_it_leads():
    """MC-3 (receipts 12-06 #6) on FireRed's real world.json (FR3D_GAME_DATA's world.json, else data/world.json; skipped without it): Mt. Moon B1F's
    (45, 4) up to Route 4 and Rock Tunnel 1F's (17, 2) up to Route 10 stand on MB_LADDER cells, so their ladders stay; Rock Tunnel 1F's
    (18, 37) to Route 10 is its cave exit (not a ladder cell, not a cave floor) and has none."""
    import import_letsgo_field as f
    try:
        maps = f.world()
    except FileNotFoundError as e:
        try:
            import pytest
            pytest.skip('no FireRed world.json: %s' % e)
        except ImportError:
            print('skipped: no FireRed world.json')
            return
    b1f, rt1 = maps['mt_moon_b1f'], maps['rock_tunnel_1f']
    assert area_rules.is_ladder_cell(b1f, 45, 4) and area_rules.is_ladder_cell(rt1, 17, 2)
    assert not area_rules.is_ladder_cell(rt1, 18, 37)
    rows = f.plan()
    assert ((45, 4), 'route4') in f.ladder_places(b1f)
    on = f.ladder_places(rt1)
    assert ((17, 2), 'route10') in on and ((18, 37), 'route10') not in on


if __name__ == '__main__':
    for name, f in list(globals().items()):
        if name.startswith('test_'):
            f()
    print('ok')
