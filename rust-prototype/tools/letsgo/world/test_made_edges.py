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
    names = ('grass01_com_soil01_com', 'area02_tree2_tree_miki', 'tree001_newsha1', 'cliff01_com_grass01_com')
    materials = [dict(name=n, shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={}) for n in names]
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)]

    def shape(material, corners):
        data = b''.join(struct.pack('<3f2f', x * 100, y * 100, z * 100, 0, 0) for x, y, z in corners)
        return dict(polys=[dict(material=material, faces=list(range(len(corners))))], attrs=attrs, data=data)

    face = [p for i in range(12) for x in (i / 2,) for p in ((x, 0, 5), (x + 0.5, 0, 5), (x, 1, 5))]      # six cells of straight cliff
    meshes = [shape(0, [(1, 0, 8), (2, 0, 8), (1, 0, 9)]), shape(1, [(9, 0, 9), (9.4, 0, 9), (9, 2, 9)]), shape(2, [(9, 2, 9), (9.4, 2, 9), (9, 3, 9)]),
              shape(3, face)]
    model = dict(textures=['leaf'], materials=materials, bones=[part()], meshes=meshes, groups=[dict(bone=0, mesh=i) for i in range(4)])
    settings = [dict(name=n, shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='leaf', sampler={})]) for n in names]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, src, work: (model, settings, folder(tmp_path / 'tex', leaf=(40, 120, 40, 255))))
    (tmp_path / 'zones').mkdir()
    for name in ('road001', 'road003'):
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone=name, origin=[0, 0], width=10, height=10, source=dict(pack='made/up'))))
    (tmp_path / 'zones' / 'isle.json').write_text(json.dumps(dict(zone='isle', kind='route', origin=[0, 0], width=5, height=3,
                                                                  cells=['#####', '.....', '#####'], walls=['rrrrt', '     ', 'ttttt'])))
    assert 'isle' in make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None)
    pieces = json.loads((tmp_path / 'models' / 'isle.json').read_text())['pieces']
    worn_by = {p['model']: tuple(box_of(tmp_path / p['model'])[1]) for p in pieces}
    cliffs = [(p['at'], p['turn'], p['scale']) for p in pieces if 'cliff01_com_grass01_com' in worn_by[p['model']]]
    assert ([2.0, 0.0, 1], 0, [1.0, 1, 1]) in cliffs      # one length under the four rock cells, facing the floor
    tops = sorted(p['at'][0] for p in pieces if worn_by[p['model']] == ('grass01_com_soil01_com',) and p['at'][1] == 1.0)
    assert tops == [0.5, 1.5, 2.5, 3.5]
    trees = [p for p in pieces if 'tree001_newsha1' in worn_by[p['model']]]
    assert len(trees) == 6      # the one wall cell of the first row that is a tree, and the last row's five: none on rock


def test_a_fence_or_a_hedge_runs_through_the_middle_of_its_cells_along_the_way_they_touch():
    row, column = [(1, 2), (2, 2), (3, 2)], [(6, 0), (6, 1)]
    got = made_edges.through(row + column + [(9, 9)], 2)
    assert got == [((1.75, 2.5), 0, 0.75), ((3.25, 2.5), 0, 0.75), ((9.5, 9.5), 0, 0.5), ((6.5, 1.0), 90, 1.0)]


def test_the_table_has_a_length_of_let_s_go_s_own_for_each_kind_that_is_no_tree():
    with open(make_zone.DRESS, encoding='utf-8') as f:
        assert sorted(json.load(f)['edges']) == ['b', 'f', 'g', 'h', 'r', 's', 'w']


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
