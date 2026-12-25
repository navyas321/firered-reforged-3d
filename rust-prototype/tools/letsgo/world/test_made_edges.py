"""Where a place Let's Go lacks has rock in FireRed, a straight length of Let's Go's cliff stands along the run; no tree stands there."""
import json
import os
import struct

import make_zone
import wall_kinds
from world import made_edges
from test_make_zone import box_of, folder, part


def test_a_blocked_cell_says_what_fire_red_draws_there():
    """FireRed's own lists of its metatiles by kind; a rocky shore is in none and stands at the water."""
    place = dict(cells=[0x400 | 0x1e, 0x72, 0x99, 0x1cb, 0, 0x2f4, 0x3400 | 0xe6, 7], tree_metatiles=[0x1e], stone_metatiles=[0x72], bush_metatiles=[0x2f4],
                 fence_metatiles=[0xe6], sign_metatiles=[])
    assert wall_kinds.of(place, ['####~###']) == ['tr?w bf?']


def test_a_run_of_cells_is_covered_by_as_few_lengths_as_hold_it():
    row = [(x, 2) for x in range(1, 7)]      # six cells, open to the south
    got = made_edges.along(row, {(x, 3) for x in range(8)}, 4)
    assert got == [((2.5, 3), 0, 0.75), ((5.5, 3), 0, 0.75)]
    assert made_edges.along([(3, 0), (3, 1)], {(4, 0), (4, 1)}, 4) == [((4, 1.0), 90, 0.5)]


def test_an_added_route_s_rock_wears_let_s_go_s_cliff_along_its_run_with_ground_on_top(tmp_path, monkeypatch):
    names = ('grass01_com_soil01_com', 'area02_tree2_tree_miki', 'tree004_sha', 'cliff01_com_grass01_com', 'cliff07_com_grass01_com')
    materials = [dict(name=n, shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={}) for n in names]
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)]

    def shape(material, corners):
        data = b''.join(struct.pack('<3f2f', x * 100, y * 100, z * 100, 0, 0) for x, y, z in corners)
        return dict(polys=[dict(material=material, faces=list(range(len(corners))))], attrs=attrs, data=data)

    face = [p for i in range(12) for x in (i / 2,) for p in ((x, 0, 5), (x + 0.5, 0, 5), (x, 0.5, 5))]      # six cells of straight half course
    meshes = [shape(0, [(1, 0, 8), (2, 0, 8), (1, 0, 9)]), shape(1, [(9, 0, 9), (9.4, 0, 9), (9, 2, 9)]), shape(2, [(9, 2, 9), (9.4, 2, 9), (9, 3, 9)]),
              shape(3, face),
              shape(4, [p for i in range(8) for x in (i,) for p in ((x, 0, 5), (x + 1, 0, 5), (x + 1, 1, 5), (x, 0, 5), (x + 1, 1, 5), (x, 1, 5))])]      # its wall
    model = dict(textures=['leaf'], materials=materials, bones=[part()], meshes=meshes, groups=[dict(bone=0, mesh=i) for i in range(5)])
    settings = [dict(name=n, shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='leaf', sampler={})]) for n in names]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, src, work: (model, settings, folder(tmp_path / 'tex', leaf=(40, 120, 40, 255))))
    (tmp_path / 'zones').mkdir()
    for name in ('road001', 'road003', 'road025'):
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone=name, origin=[0, 0], width=10, height=10, source=dict(pack='made/up'))))
    (tmp_path / 'zones' / 'isle.json').write_text(json.dumps(dict(zone='isle', kind='route', origin=[0, 0], width=5, height=3,
                                                                  cells=['#####', '.....', '#####'], walls=['rrrrt', '     ', 'ttttt'])))
    assert 'isle' in make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None)
    pieces = json.loads((tmp_path / 'models' / 'isle.json').read_text())['pieces']
    worn_by = {p['model']: tuple(box_of(tmp_path / p['model'])[1]) for p in pieces}
    cliffs = [(p['at'], p['turn'], p['scale']) for p in pieces if 'cliff01_com_grass01_com' in worn_by[p['model']]]
    assert cliffs == [([0, 0, 0], 0, [1, 1, 1])], 'the made ground alone wears the course: no cut piece stands on a side'
    lid = [corners for p in pieces if p['at'] == [0, 0, 0] for _, corners in make_zone.made_triangles((tmp_path / p['model']).read_bytes())
           if all(abs(c[1] - 0.5) < 1e-4 for c in corners)]      # the made ground's top of the rock (made_ground.py)
    assert lid and (min(c[0] for t in lid for c in t), max(c[0] for t in lid for c in t)) == (0, 3.75)      # its end beside the tree leans too
    trees = [p for p in pieces if 'tree004_sha' in worn_by[p['model']]]
    assert len(trees) == 6      # the one wall cell of the first row that is a tree, and the last row's five: none on rock


def test_a_fence_or_a_hedge_runs_through_the_middle_of_its_cells_along_the_way_they_touch():
    row, column = [(1, 2), (2, 2), (3, 2)], [(6, 0), (6, 1)]
    got = made_edges.through(row + column + [(9, 9)], 2)
    assert got == [((1.75, 2.5), 0, 0.75), ((3.25, 2.5), 0, 0.75), ((9.5, 9.5), 0, 0.5), ((6.5, 1.0), 90, 1.0)]


def test_the_table_has_a_length_of_let_s_go_s_own_for_each_kind_that_is_no_tree():
    with open(make_zone.DRESS, encoding='utf-8') as f:
        # 'l' and 'c' are no wall letters of FireRed's: Let's Go's ledge lips, outdoors and in a cave,, laid at a hop where its ground has no step (BUG-4e661329)
        assert sorted(json.load(f)['edges']) == ['b', 'c', 'f', 'g', 'h', 'l', 'r', 's', 'w']


def test_a_tile_in_no_list_is_told_by_what_it_does_or_by_its_tileset_s_own_number():
    """A signpost, a warp door and a rock in the sea by their behaviour; the Safari's hedge edge and a Sevii roof by tileset and number."""
    place = dict(cells=[0x2, 0x62, 0x1d3, 0x304, 0x2f1, 0x304], behaviors=[0x84, 0x69, 0x15, 0, 0, 0], tilesets=['primary/general', 'secondary/fuchsia_city'])
    assert wall_kinds.of(place, ['######']) == ['shwb?b']      # 0x2f1 is a roof in the Sevii tileset alone
    assert wall_kinds.of(dict(place, tilesets=['primary/general', 'secondary/sevii_islands_123']), ['######']) == ['shw?h?']


def test_a_sign_s_cell_gets_let_s_go_s_signboard_and_a_building_s_front_only_ground():
    with open(make_zone.DRESS, encoding='utf-8') as f:
        edges = json.load(f)['edges']
    assert edges['s']['material'] == 'signboard' and 'from' not in edges['h']
    dress = dict(floor=dict(ground='floor.glb'), wall='tree.glb', edges=dict(h=dict(model=None, top=0, length=1)))
    zone = dict(cells=['##', '..'], walls=['h?', '  '])
    got = [p['model'] for p in make_zone.dressed(zone, dress)]
    assert got == ['floor.glb', 'floor.glb', 'floor.glb', 'tree.glb']      # the floor, the front's ground, no tree on it


def test_the_next_tiles_looked_at_are_house_fronts_roofs_ruin_stone_and_a_path_s_sand_edge():
    cells = [0x296, 0x2ae, 0x2ad, 0x2af, 0x29e, 0x28e]
    assert wall_kinds.of(dict(cells=cells, tilesets=['primary/general', 'secondary/sevii_islands_123']), ['######']) == ['hhhhhh']
    assert wall_kinds.of(dict(cells=[0x2e9, 0x2d9, 0xdb, 0xdd], tilesets=['primary/general', 'secondary/sevii_islands_67']), ['####']) == ['hrgg']
    with open(make_zone.DRESS, encoding='utf-8') as f:
        assert json.load(f)['edges']['g'] == {'top': 0}


def test_a_center_s_front_a_harbour_s_roof_small_trees_a_boulder_and_a_ruin_s_front_are_named():
    """The next five kinds of blocked cell in no list of FireRed's, each looked at in its own tiles."""
    def place(second, *metatiles):
        return dict(cells=list(metatiles), tilesets=['primary/general', second], behaviors=[0] * len(metatiles))
    assert wall_kinds.of(place('secondary/sevii_islands_45', 0x60, 0x61, 0x186, 0x2cc, 0x23, 0x309), ['######']) == ['hhhhtw']
    assert wall_kinds.of(place('secondary/fuchsia_city', 0x30b), ['#']) == ['t']
    assert wall_kinds.of(place('secondary/sevii_islands_67', 0x2e0, 0x2e2), ['##']) == ['rr']
    assert wall_kinds.of(place('secondary/sevii_islands_123', 0x2cc, 0x309), ['##']) == ['??'], 'a number means its own tileset\'s tile'


def test_the_sevii_houses_walls_and_roofs_a_center_s_and_rest_house_s_wall_a_path_and_a_rock_edge_are_named():
    def place(second, *metatiles):
        return dict(cells=list(metatiles), tilesets=['primary/general', second], behaviors=[0] * len(metatiles))
    assert wall_kinds.of(place('secondary/sevii_islands_45', 0x289, 0x299, 0x29b, 0x29c, 0x29d), ['#####']) == ['hhhhh']
    assert wall_kinds.of(place('secondary/sevii_islands_123', 0x286, 0x287, 0x29f), ['###']) == ['hhh']
    assert wall_kinds.of(place('secondary/sevii_islands_67', 0x289, 0x299), ['##']) == ['hh']
    assert wall_kinds.of(place('secondary/fuchsia_city', 0x2cd, 0x19f, 0xd4, 0x207), ['####']) == ['hhgr']


def test_a_center_s_and_a_mart_s_roof_and_wall_a_sevii_house_a_path_and_a_fence_post_are_named():
    def place(second, *metatiles):
        return dict(cells=list(metatiles), tilesets=['primary/general', second], behaviors=[0] * len(metatiles))
    assert wall_kinds.of(place('secondary/sevii_islands_67', 0x48, 0x49, 0x4a, 0x33, 0x41, 0x63), ['######']) == ['hhhhhh']
    assert wall_kinds.of(place('secondary/sevii_islands_67', 0x291, 0x29b, 0x29c, 0x28a, 0x28b, 0x28c, 0x28d, 0x295), ['########']) == ['hhhhhhhh']
    assert wall_kinds.of(place('secondary/sevii_islands_45', 0xdc, 0xf8), ['##']) == ['gf']


def test_the_sevii_houses_the_other_rooftops_and_the_islands_edges_are_named():
    def place(second, *metatiles):
        return dict(cells=list(metatiles), tilesets=['primary/general', second], behaviors=[0] * len(metatiles))
    assert wall_kinds.of(place('primary/general', 0x4b, 0x30, 0x31, 0x58, 0x187, 0x50, 0x197), ['#######']) == ['hhhhhhh']
    assert wall_kinds.of(place('secondary/sevii_islands_45', 0x2f1, 0x2fe, 0x28a, 0x28d, 0x295, 0x2e2, 0x291), ['#######']) == ['hhhhhhh']
    assert wall_kinds.of(place('secondary/sevii_islands_123', 0x2a7, 0x28f, 0x2a6, 0x2a5, 0x2a9), ['#####']) == ['hhhhh']
    assert wall_kinds.of(place('secondary/sevii_islands_67', 0x29d), ['#']) == ['h']
    assert wall_kinds.of(place('secondary/fuchsia_city', 0x2c4, 0x2c6, 0x2cc, 0x2ce), ['####']) == ['hhhh']
    assert wall_kinds.of(place('primary/general', 0xe4, 0x1e6), ['##']) == ['gg']
    assert wall_kinds.of(place('primary/general', 0xe8, 0xeb), ['##']) == ['ff']
    assert wall_kinds.of(place('secondary/sevii_islands_123', 0x327), ['#']) == ['f']
    assert wall_kinds.of(place('secondary/sevii_islands_67', 0x31d, 0x31f), ['##']) == ['rr']
    assert wall_kinds.of(place('secondary/sevii_islands_45', 0x307, 0x281), ['##']) == ['rr']
    assert wall_kinds.of(place('primary/general', 0x1b), ['#']) == ['t']
    assert wall_kinds.of(place('secondary/sevii_islands_67', 0x363, 0x364, 0x365), ['###']) == ['ttt']
    assert wall_kinds.of(place('secondary/sevii_islands_123', 0x340, 0x343), ['##']) == ['tt']


def test_the_last_houses_shops_pillars_and_cliff_feet_are_named_and_a_stall_s_goods_are_not():
    def place(second, *metatiles):
        return dict(cells=list(metatiles), tilesets=['primary/general', second], behaviors=[0] * len(metatiles))
    assert wall_kinds.of(place('secondary/fuchsia_city', 0x2c7, 0x2d1, 0x2d3, 0x2d7), ['####']) == ['hhhh']
    assert wall_kinds.of(place('secondary/sevii_islands_67', 0x34b, 0x31b, 0x2c3), ['###']) == ['hhh']
    assert wall_kinds.of(place('primary/general', 0x3b, 0x18f), ['##']) == ['hh']
    assert wall_kinds.of(place('secondary/sevii_islands_67', 0x2bf, 0x2c6, 0x2cb, 0x2cd, 0x315, 0x33c, 0x33e, 0x32e, 0x367), ['#########']) == ['rrrrrrrrr']
    assert wall_kinds.of(place('primary/general', 0x133), ['#']) == ['r']
    assert wall_kinds.of(place('secondary/sevii_islands_123', 0x31f, 0x383, 0x38b, 0x2b0, 0x2b2, 0x283, 0x284, 0x285, 0x289, 0x28a, 0x28d, 0x295, 0x299, 0x29a, 0x29d, 0x2e9, 0x2ea, 0x2ed), ['##################']) == ['hhhhhhhhhhhhhhhhhh']
    assert wall_kinds.of(place('secondary/sevii_islands_123', 0x32a), ['#']) == ['f']
    assert wall_kinds.of(place('secondary/sevii_islands_123', 0x311), ['#']) == ['t']
    assert wall_kinds.of(place('secondary/sevii_islands_45', 0x284, 0x30b, 0x2c3, 0x2a8, 0x2a9, 0x2aa, 0x2ab, 0x2b0, 0x2b3, 0x2b8, 0x2ba, 0x2bb, 0x2f0, 0x2f2, 0x28b, 0x28c, 0x2fd, 0x2ff, 0x310, 0x313, 0x30d, 0x30e, 0x30f), ['#######################']) == ['hhhhhhhhhhhhhhhhhhhhhhh']
    assert wall_kinds.of(place('secondary/sevii_islands_45', 0x2c8, 0x2c9, 0x2d0, 0x2d1, 0x2d8, 0x2d9), ['######']) == ['rrrrrr']
    assert wall_kinds.of(place('secondary/sevii_islands_45', 0x30a), ['#']) == ['w']
    assert wall_kinds.of(place('secondary/sevii_islands_67', 0x310, 0x313), ['##']) == ['tt']
    # the stall's goods were '?' until the order to stand them as a stall (R15), each tile the thing that looks like it: crate 'm', pot 'o',
    # flower tub 'n', pole 'i'
    assert wall_kinds.of(place('secondary/sevii_islands_123', 0x2a0, 0x2ab, 0x2b3, 0x2b8, 0x2b9, 0x2ba, 0x2bb, 0x2bc), ['########']) == ['mmmioino']


def test_a_run_of_cells_takes_the_longest_lengths_that_cover_it_and_a_corner_where_two_open_sides_meet():
    """One straight length repeated looked made: the run's shape chooses its pieces (lengths 4, 2 and 1, and Let's Go's own corner)."""
    cells = [(x, 0) for x in range(8)]
    open_ = {(x, 1) for x in range(8)} | {(8, 0)}      # open to the south along it, and to the east at its end
    got = made_edges.shaped(cells, open_, [4, 2, 1], corner=True)
    corners = [p for p in got if p[3] == 'corner']
    assert corners == [((7.5, 0.5), 0, 1.0, 'corner')]      # south and east of the last cell: one corner, facing both
    assert sorted((p[0], p[3]) for p in got if p[3] != 'corner') == [((2.0, 1), 4), ((5.0, 1), 2), ((6.5, 1), 1)]
    assert all(p[2] == 1.0 for p in got), 'no length is squeezed'
    plain = made_edges.shaped(cells, open_, [4, 2, 1], corner=False)
    assert not [p for p in plain if p[3] == 'corner'] and sum(p[3] for p in plain if p[1] == 0) == 8
    assert [(p[1], p[3]) for p in made_edges.shaped([(2, 2)], {(3, 2), (2, 1)}, [1], corner=True)] == [(90, 'corner')]      # east and north


def cliff_model():
    """An L of cliff: six cells of south face on z = 5 that turn north at x = 6 into three cells of east face; one short piece elsewhere."""
    def quad(a, b, c, d, n):
        return [(p, n) for p in (a, b, c, a, c, d)]
    corners = []
    for i in range(6):
        corners += quad((i, 0, 5), (i + 1, 0, 5), (i + 1, 1, 5), (i, 1, 5), (0, 0, 1))
    for k in range(3):
        corners += quad((6, 0, 5 - k), (6, 0, 4 - k), (6, 1, 4 - k), (6, 1, 5 - k), (1, 0, 0))
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)]
    data = b''.join(struct.pack('<6f', *[v * 100 for v in p], *n) for p, n in corners)
    mesh = dict(polys=[dict(material=0, faces=list(range(len(corners))))], attrs=attrs, data=data)
    return dict(materials=[dict(name='cliff01_com', shader='FieldObjectShader')], bones=[part()], meshes=[mesh], groups=[dict(bone=0, mesh=0)])


def at_cells(model):
    def placed(bone, point, direction=False):
        return list(point) if direction else [c / 100 for c in point]
    return placed


def test_several_different_lengths_and_the_outer_corner_are_cut_from_let_s_go_s_own():
    model = cliff_model()
    found = made_edges.straights(model, at_cells(model), 'cliff0', 2, 3)
    assert len(found) == 3 and len({f[1][0] for f in found}) == 3, 'three lengths from three places'
    assert made_edges.straight(model, at_cells(model), 'cliff0', 2)[1] == found[0][1]
    cut, middle = made_edges.corner(model, at_cells(model), 'cliff0')
    assert middle == (5.5, 0, 4.5)      # the cell the two faces meet in
    assert sum(len(p['faces']) for m in cut['meshes'] for p in m['polys']) // 3 == 4      # its south face and its east face
    lone = dict(model, meshes=[dict(model['meshes'][0], polys=[dict(material=0, faces=list(range(36)))])])
    assert made_edges.corner(lone, at_cells(lone), 'cliff0') is None, 'a straight wall has no corner'


def test_a_wall_s_length_is_cut_from_both_its_materials_floor_to_top_and_never_from_the_top_trim_alone():
    model = cliff_model()
    attrs = model['meshes'][0]['attrs']
    trim = [(x, y, 5) for x0 in range(6) for x, y in ((x0, 2.5), (x0 + 1, 2.5), (x0 + 1, 2.7), (x0, 2.5), (x0 + 1, 2.7), (x0, 2.7))]
    mesh = dict(polys=[dict(material=1, faces=list(range(len(trim))))], attrs=attrs, data=b''.join(struct.pack('<6f', *[v * 100 for v in p], 0, 0, 1) for p in trim))
    model = dict(model, materials=model['materials'] + [dict(name='frame01', shader='FieldObjectShader')], meshes=model['meshes'] + [mesh],
                 groups=model['groups'] + [dict(bone=0, mesh=1)])
    found = made_edges.straights(model, at_cells(model), ('cliff0', 'frame0'), 2, 40, tall=3.0, foot=0)
    assert found and all(at[1] <= 0 for _, at in found), 'no length made of the trim alone'
    worn = {p['material'] for m in found[0][0]['meshes'] for p in m['polys']}
    assert worn == {0, 1}, 'the wall and the trim above it in one length'


def test_no_point_of_a_cut_lies_outside_its_length_and_height():
    """A donor's wall is a few big triangles: kept whole by their middles, a length of two carried faces ten cells long and lost the cliff's
    lower half (torn strips with sky under them)."""
    corners = [(p, (0, 0, 1)) for p in ((0, 0, 5), (10, 0, 5), (10, 3, 5), (0, 0, 5), (10, 3, 5), (0, 3, 5))]
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)]
    mesh = dict(polys=[dict(material=0, faces=list(range(6)))], attrs=attrs, data=b''.join(struct.pack('<6f', *[v * 100 for v in p], *n) for p, n in corners))
    model = dict(materials=[dict(name='cliff01_com', shader='FieldObjectShader')], bones=[part()], meshes=[mesh], groups=[dict(bone=0, mesh=0)])
    found = made_edges.straights(model, at_cells(model), 'cliff0', 2, 1)
    assert found, 'a long face still makes a length'
    cut, (mid, level, _) = found[0]
    assert cut['height'] == 3.0, 'the cliff taken whole, its height said'
    out = cut['meshes'][0]
    used = {v for p in out['polys'] for v in p['faces']}
    points = [at_cells(model)(0, struct.unpack_from('<3f', out['data'], v * 24)) for v in used]
    assert points and all(mid - 1 - 1e-4 <= x <= mid + 1 + 1e-4 and level - 1e-4 <= y <= level + 3 + 1e-4 for x, y, _ in points)
    assert abs(max(x for x, _, _ in points) - min(x for x, _, _ in points) - 2) < 1e-4, 'the whole length is covered'


def test_a_bush_is_taken_whole_not_cut_at_the_cell_s_bounds():
    """A hedge of round bushes cut a cell long was two half shells, open where the cut went: the whole bush is one run of faces that share
    corners, with the leaf cards that stick about it."""
    def quad(x, z, wide):
        a, b, c, d = (x, 0, z), (x + wide, 0, z), (x + wide, 1, z), (x, 1, z)
        return [a, b, c, a, c, d]
    corners = quad(2.6, 5, 0.4) + quad(3.0, 5, 0.4) + quad(3.1, 5, 0.1) + quad(7, 5, 0.3)      # one bush of two, its card, another's scrap
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)]
    data = b''.join(struct.pack('<6f', *[v * 100 for v in p], 0, 0, 1) for p in corners)
    mesh = dict(polys=[dict(material=0, faces=list(range(len(corners))))], attrs=attrs, data=data)
    model = dict(materials=[dict(name='tree05_01', shader='FieldObjectShader')], bones=[part()], meshes=[mesh], groups=[dict(bone=0, mesh=0)])
    cut, (mx, low, mz) = made_edges.clump(model, at_cells(model), 'tree05')
    kept = [i for m in cut['meshes'] for p in m['polys'] for i in p['faces']]
    assert sorted(kept) == list(range(18)) and (round(mx, 2), low, round(mz, 2)) == (3.0, 0, 5.0) and cut['height'] == 1
    assert made_edges.clump(model, at_cells(model), 'nothing') is None


def test_a_leaning_cut_is_stood_by_the_line_of_its_top():
    def quad(a, b, c, d, n):
        return [(p, n) for p in (a, b, c, a, c, d)]
    corners = []
    for i in range(2):
        corners += quad((i, 0, 2.4), (i + 1, 0, 2.4), (i + 1, 1, 2.0), (i, 1, 2.0), (0, 0, 1))
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)]
    data = b''.join(struct.pack('<6f', *[v * 100 for v in p], *n) for p, n in corners)
    model = dict(materials=[dict(name='cliff01_com', shader='FieldObjectShader')], bones=[part()], groups=[dict(bone=0, mesh=0)],
                 meshes=[dict(polys=[dict(material=0, faces=list(range(len(corners))))], attrs=attrs, data=data)])
    found = made_edges.straight(model, at_cells(model), 'cliff0', 2)
    assert found[1][2] == 2.0, found[1]


def test_a_raised_cut_is_the_whole_course_with_its_lip_and_foot_at_their_own_size():
    """Let's Go's cliff is two courses of half a cell, each with its own lip: a tall face takes the lower one, which runs the whole length, its
    rock alone drawn longer."""
    attrs = [dict(type=0, fmt=0, count=3)]
    lower = [(0, 1.0, 0.3), (1, 1.0, 0.3), (0, 1.15, 0.25), (0, 1.17, 0.25), (1, 1.35, 0.1), (1, 1.33, 0.1), (0, 1.48, -0.05), (1, 1.48, -0.05), (0, 1.4, 0.0)]
    upper = [(0, 1.5, -0.1), (0.6, 1.5, -0.1), (0, 1.98, -0.35)]

    def shape(low, high):
        data = b''.join(struct.pack('<3f', x * 100, y * 100, z * 100) for x, y, z in low + high)
        return dict(materials=[dict(name='cliff')], bones=[part()], groups=[dict(bone=0, mesh=0)],
                    meshes=[dict(polys=[dict(material=0, faces=list(range(len(low + high))))], attrs=attrs, data=data)])
    placed = lambda bone, v, direction=False: tuple(c / 100 for c in v)
    got = made_edges.raised(shape(lower, upper), placed, 1.0, 0.98, 2.0, 0.0)
    kept = got['meshes'][0]['polys'][0]['faces']
    points = [tuple(c / 100 for c in struct.unpack_from('<3f', got['meshes'][0]['data'], 12 * v)) for v in kept]
    assert len(points) == len(lower) and got['height'] == 2.0
    ys = [round(p[1], 3) for p in points]
    assert min(ys) == 1.0 and max(ys) == 3.0
    assert ys[2] == 1.15 and ys[6] == 3.0 and ys[8] == 2.92      # the foot and the lip at their own size
    assert min(p[2] for p in points if p[1] > 2.99) > 0.0      # all of it in front of the face
    assert made_edges.raised(shape(lower, upper), placed, 1.0, 0.4, 2.0, 0.0) is None      # one course: nothing to leave out
    short = [(x * 0.5, y, z) for x, y, z in lower]
    assert made_edges.raised(shape(short, [(1, 1.5, 0), (0, 1.5, 0), (1, 1.98, 0)]), placed, 1.0, 0.98, 2.0, 0.0) is None


def test_the_half_of_a_side_no_neighbour_lies_beside_is_carried_on():
    """Three Island (3,32) and Two Island (13,6): sky past the edge. The neighbour covered half the side, so the whole side counted as closed."""
    import skirt
    zone = dict(zone='z', kind='town', width=4, height=4, cells=['....'] * 4, joins=[dict(to='n', side='west', offset=[-9, 0])])
    zones = dict(n=dict(width=9, height=2))
    cells, _ = skirt.skirt(zone, skirt.open_sides(zone, set(), zones), zones=zones)
    past = {(x, z) for x, z, _ in cells if x < 0}
    assert {(-1, 2), (-1, 3)} <= past and not {(-1, 0), (-1, 1)} & past
    assert 'west' not in skirt.open_sides(dict(zone, joins=[dict(to='n', side='west', offset=[-9, 0])]), set(), dict(n=dict(width=9, height=4)))


def test_on_sides_names_the_ends_at_inside_corners():
    """An L of rock: a south run that meets a west face going on south from its east end; each is mitred at that one end."""
    side = lambda cell, turn, line, start, length: dict(cell=cell, turn=turn, line=line, start=start, length=length, foot=0.0, high=1.0, low_role='grass')
    south = [side((0, 0), 0, 1.0, 0.0, 1.0), side((1, 0), 0, 1.0, 1.0, 1.0)]
    west = [side((2, 1), 270, 2.0, 1.0, 1.0)]
    got = {(turn, middle): ends for middle, turn, _, _, _, _, _, ends in made_edges.on_sides(south + west, lambda *_: [2, 1], False)}
    assert got == {(0, (1.0, 1.0)): (False, True), (270, (2.0, 1.5)): (True, False)}


def banded_donor():
    """A made-up course of two cells as Let's Go holds one: rows at its own heights, each its way back, with two further sets and a colour."""
    heights, backs = (0.0, 0.17, 0.39, 0.63, 0.88, 1.0), (0.0, 0.05, 0.11, 0.37, 0.41, 0.5)
    fringe, colour = (0.95, 0.99, 0.99, 0.6, 0.52, 0.47), ((46, 123, 110, 255), (255,) * 4, (255,) * 4, (255,) * 4, (255,) * 4, (80, 122, 117, 255))
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=4, fmt=0, count=2), dict(type=5, fmt=0, count=2), dict(type=7, fmt=3, count=4)]
    data, faces, n = bytearray(), [], 0
    for i in range(5):
        for x0 in range(2):
            corners = [(x0, i), (x0 + 1, i), (x0 + 1, i + 1), (x0, i + 1)]
            for x, k in corners:
                bare = i in (1, 2)
                data += struct.pack('<10f4B', x * 100, (1.0 + heights[k]) * 100, (2.5 - backs[k]) * 100, 0, 0, 1, 8 + 0.5 * x, heights[k],
                                    -0.05 if bare else 8 + 0.5 * x, fringe[k], *colour[k])
            faces += [n, n + 1, n + 2, n, n + 2, n + 3]
            n += 4
    material = dict(name='cliff03_com', shader='FieldCliffShader01')
    bone = dict(name='part', parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))
    return dict(materials=[material], bones=[bone], groups=[dict(bone=0, mesh=0)],
                meshes=[dict(polys=[dict(material=0, faces=faces)], attrs=attrs, data=bytes(data))])


def test_a_course_s_profile_is_its_rows_by_height():
    placed = lambda bone, v, direction=False: tuple(v) if direction else tuple(c / 100 for c in v)
    got = made_edges.profile(banded_donor(), placed, 'cliff03_com', 1.0, (0.0, 0.17, 0.39, 0.63, 0.88, 1.0))
    assert [r['up'] for r in got['rows']] == [0.0, 0.17, 0.39, 0.63, 0.88, 1.0]
    assert [r['back'] for r in got['rows']] == [0.0, 0.05, 0.11, 0.37, 0.41, 0.5] and got['high'] == 1.0
    assert abs(got['rate'] - 0.5) < 0.01
    assert [r['fringe'] and r['fringe'][0] for r in got['rows']] == [0.5, 0.5, None, 0.5, 0.5, 0.5]      # bare rock between foot and lip
    assert got['rows'][0]['fringe'][1] == 0.95 and got['rows'][0]['colour'] == (46, 123, 110, 255) and got['rows'][2]['colour'] == (255,) * 4
    assert abs(got['rows'][3]['up_value'] - 0.63) < 0.01


def test_a_cave_s_length_holds_only_what_looks_out_of_the_wall_from_its_crest_to_its_foot():
    """A cave donor's wall kept every face by its middle: its flat top behind, its side walls and the facing bank across the passage came with the
    length and lay as plates over the walked floor."""
    faces = []
    def tri(normal, *corners):
        faces.extend((p, normal) for p in corners)
    for x in range(4):      # the wall: foot at (y 0, z 5.5), crest at (y 1, z 5.0)
        tri((0, 0.447, 0.894), (x, 0, 5.5), (x + 1, 0, 5.5), (x + 1, 1, 5.0))
        tri((0, 0.447, 0.894), (x, 0, 5.5), (x + 1, 1, 5.0), (x, 1, 5.0))
        tri((0, 1, 0), (x, 1, 5.0), (x + 0.5, 1, 3.5), (x + 1, 1, 5.0))      # its flat top behind
    tri((0, 1, 0), (0, 0.5, 5.7), (1, 0.5, 6.6), (2, 0.5, 5.7))      # the facing bank's top
    tri((1, 0, 0), (1, 0, 4.6), (1, 0, 5.4), (1, 1, 4.6))      # a side wall
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)]
    mesh = dict(polys=[dict(material=0, faces=list(range(len(faces))))], attrs=attrs,
                data=b''.join(struct.pack('<6f', *[v * 100 for v in p], *n) for p, n in faces))
    model = dict(materials=[dict(name='cliff01_com', shader='FieldObjectShader')], bones=[part()], meshes=[mesh], groups=[dict(bone=0, mesh=0)])
    cut, (mid, level, _) = made_edges.straights(model, at_cells(model), 'cliff0', 2, 1, boxed=True)[0]
    out = cut['meshes'][0]
    used = {v for p in out['polys'] for v in p['faces']}
    points = [at_cells(model)(0, struct.unpack_from('<3f', out['data'], v * 24)) for v in used]
    assert cut['height'] == 1.0 and level == 0
    assert all(5.0 - 1e-4 <= z <= 5.6 + 1e-4 for _, _, z in points), 'from the crest s line to 0.1 in front of the foot s'
    assert abs(max(x for x, _, _ in points) - min(x for x, _, _ in points) - 2) < 1e-4, 'the whole length'
    normals = [struct.unpack_from('<3f', out['data'], v * 24 + 12) for v in used]
    assert all(abs(n[0]) < 0.5 for n in normals), 'no side wall'


def donor_of(faces):
    """A made-up donor of the triangles `faces` [(point, its normal)], three a face."""
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)]
    mesh = dict(polys=[dict(material=0, faces=list(range(len(faces))))], attrs=attrs,
                data=b''.join(struct.pack('<6f', *[v * 100 for v in p], *n) for p, n in faces))
    return dict(materials=[dict(name='cliff01_com', shader='FieldObjectShader')], bones=[part()], meshes=[mesh], groups=[dict(bone=0, mesh=0)])


def cut_points(cut):
    out = cut['meshes'][0]
    used = {v for p in out['polys'] for v in p['faces']}
    return [at_cells(None)(0, struct.unpack_from('<3f', out['data'], v * 24)) for v in used]


def test_a_cave_s_corner_is_cut_from_the_faces_that_look_out_and_says_its_own_height():
    """Seafoam's corner is half a course with the wall across the passage 0.3 in front of it: the strip stood on the walk and was read as
    the corner's height."""
    faces = []
    def quad(normal, a, b, c, d):
        faces.extend((p, normal) for p in (a, b, c, a, c, d))
    quad((0, 0.447, 0.894), (2, 0, 3.0), (3, 0, 3.0), (3, 0.5, 2.75), (2, 0.5, 2.75))      # the south face, in cell (2, 2)
    quad((0.894, 0.447, 0), (3.0, 0, 3), (3.0, 0, 2), (2.75, 0.5, 2), (2.75, 0.5, 3))      # the east face
    quad((-1, 0, 0), (3.2, 0, 2), (3.2, 0, 3.4), (3.2, 1.0, 3.4), (3.2, 1.0, 2))      # the wall across the passage
    model = donor_of(faces)
    cut, middle = made_edges.corner(model, at_cells(model), 'cliff0', boxed=True)
    assert middle == (2.5, 0, 2.5) and cut['height'] == 0.5
    assert max(x for x, _, _ in cut_points(cut)) <= 3.1 + 1e-4


def test_a_run_too_short_for_its_shortest_cut_takes_no_piece_of_a_cave():
    """A length of 4 was squeezed to an eighth on a pit's half cell side: needles at the ladders."""
    side = lambda length: [dict(cell=(0, 0), turn=0, line=1.0, start=0.0, length=length, foot=0.0, high=1.0, low_role='grass')]
    assert made_edges.on_sides(side(0.5), lambda *_: [4], False, whole=True) == []
    assert [row[2] for row in made_edges.on_sides(side(1.0), lambda *_: [1], False, whole=True)] == [1.0]


def test_a_cave_s_length_is_taken_from_a_whole_wall_not_from_the_fullest_tongue():
    """A tongue of many small faces had the most of them and was cut, though its top band covers half of it: gaps down to the slope."""
    faces = []
    def quad(a, b, c, d):
        faces.extend((p, (0, 0, 1)) for p in (a, b, c, a, c, d))
    for half in range(4):      # the tongue at x 10..12: its foot band whole, its top band over half of it
        x = 10 + half / 2
        quad((x, 0, 5), (x + 0.5, 0, 5), (x + 0.5, 0.5, 5), (x, 0.5, 5))
    for half in range(2):
        x = 10 + half / 2
        quad((x, 0.5, 5), (x + 0.5, 0.5, 5), (x + 0.5, 1, 5), (x, 1, 5))
    for x in range(2):      # a plain wall at x 0..2, whole, of fewer faces
        quad((x, 0, 5), (x + 1, 0, 5), (x + 1, 1, 5), (x, 1, 5))
    model = donor_of(faces)
    found = made_edges.straights(model, at_cells(model), 'cliff0', 2, 1, boxed=True)
    assert found and found[0][1][0] == 1.0


def test_a_corner_wholly_under_the_water_is_no_sea_rock_s_corner():
    """Tanoby: the donor's footing under the sea was cut as the outer corner and stood a cell high over the water, grey shards."""
    model = cliff_model()
    sunk = lambda bone, point, direction=False: at_cells(model)(bone, point, direction) if direction else [
        v * (0.44 if n == 1 else 1) - (0.5 if n == 1 else 0) for n, v in enumerate(at_cells(model)(bone, point, direction))]
    assert made_edges.corner(model, sunk, 'cliff0') is not None
    assert made_edges.corner(model, sunk, 'cliff0', over=0.0) is None
    assert made_edges.corner(model, at_cells(model), 'cliff0', over=0.0)[1] == (5.5, 0, 4.5)
    deep = lambda bone, point, direction=False: at_cells(model)(bone, point, direction) if direction else [
        v - (0.5 if n == 1 else 0) for n, v in enumerate(at_cells(model)(bone, point, direction))]
    assert made_edges.corner(model, deep, 'cliff0', over=0.0)[1][1] == 0.0      # not lifted a cell by its footing


def test_a_course_s_rows_say_which_material_the_donor_wears_up_to_each():
    """A cave's course: its foot's material to the seam, the upper one from there to the crest."""
    donor = banded_donor()
    donor['materials'] = [dict(name='cliff03_grd002', shader='FieldCliffShader01'), dict(name='cliff03_grd004', shader='FieldCliffShader01')]
    mesh = donor['meshes'][0]
    faces = mesh['polys'][0]['faces']      # five bands of two quads each, twelve corners a band, the foot first
    mesh['polys'] = [dict(material=0, faces=faces[:24]), dict(material=1, faces=faces[24:])]
    placed = lambda bone, v, direction=False: tuple(v) if direction else tuple(c / 100 for c in v)
    got = made_edges.profile(donor, placed, 'cliff03', 1.0, (0.0, 0.39, 0.88, 1.0), worn_by_row=True)
    assert [r['material'] for r in got['rows']] == [0, 0, 1, 1]
    assert 'material' not in made_edges.profile(donor, placed, 'cliff03', 1.0, (0.0, 1.0))['rows'][0]
