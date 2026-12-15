"""Tests for world_gaps_report.py on a small made-up map (no game files)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import world_gaps_report as r

TREE = 0x0e


def made_up_map():
    # 4 x 2 cells. Row 0: a tree block at x 0-1 (anchor at the even cell 0,0), a tree cell at x 3 whose block anchor
    # (2, 0) is not a tree (so nothing is drawn on it), and an open cell at x 2. Row 1: a plain blocked cell at x 0
    # (a cube is drawn), open cells elsewhere.
    tiles = ['XX.X', 'X...']
    cells = [TREE | 1 << 10, TREE | 1 << 10, 1, TREE | 1 << 10,
             TREE | 1 << 10, 1, 1, 1]
    cells[4] = 0x50 | 1 << 10  # row 1, x 0: blocked, not a tree
    return dict(id='t', tiles=tiles, cells=cells, behaviors=[0] * 8, props=[], warps=[], connections=[], indoor=False)


def test_blocked_tile_with_nothing_drawn_is_listed_and_covered_ones_are_not():
    m = made_up_map()
    blocked, looks = r.blocked_lists(m, r.kit_cover(m))
    assert [b['tile'] for b in blocked] == [[3, 0]]
    assert blocked[0]['covered'] < 0.5
    # The tree block at (0, 0) covers (1, 1) too, an open cell: it looks blocked and is open.
    assert [x['tile'] for x in looks] == [[1, 1]]



def cave_exit_map():
    # A cave, 3 x 3: rock round a south arrow warp at (1, 1); its way out is the rock (1, 2) below it, the exit's opening.
    tiles = ['XXX', 'X.X', 'XXX']
    beh = [0] * 9
    beh[1 * 3 + 1] = 0x65
    return dict(id='c', tiles=tiles, cells=[0x50 | 1 << 10] * 9, behaviors=beh, props=[], warps=[dict(at=[1, 1], map='x', to=[0, 0])],
                connections=[], indoor=False, map_type='MAP_TYPE_UNDERGROUND', stone_metatiles=[], bush_metatiles=[], fence_metatiles=[])


def test_no_filler_stands_in_an_exit_opening_and_the_rock_beside_it_is_held_by_the_opening_not_the_mouths_box():
    # look|any|filler-stands-in-exit-openings (world_fill.rs fillers, mouth_cells, filler_boxes).
    m = cave_exit_map()
    got = {(x, z) for x, z, _ in r.fillers(m, lambda x, z: 0.0, False, ())}
    assert (1, 2) not in got and (0, 2) in got and (2, 2) in got
    mouth = [-0.5, 2.5, -0.5, 2.5]
    assert r.filler_boxes(m, [mouth]) == [[0.5, 1.5, 1.5, 2.5]]
    x, _, size = r.bush_spot((0, 2), r.filler_boxes(m, [mouth]), cave=True)
    assert size == 1.0 and x + r.CAVE_BUSH_REACH <= 0.5 + 1e-9
    assert r.bush_spot((0, 2), [mouth], cave=True)[2] == 0.3, 'inside the box, as before'
    house = [5.5, 7.5, 0.5, 2.5]
    assert r.filler_boxes(m, [house]) == [house]
    outdoors = dict(m, map_type='MAP_TYPE_ROUTE')      # a gatehouse's arrow warp: its box is a building's
    assert r.filler_boxes(outdoors, [mouth]) == [mouth] and (1, 2) not in {(x, z) for x, z, _ in r.fillers(outdoors, lambda x, z: 0.0, False, ())}



def test_the_rock_beside_an_exit_keeps_its_crown_out_of_the_cell_in_front_of_it():
    # BUG-17b513b8 (world_fill.rs filler_boxes, jamb_fronts): a cave, 5 x 3: a south arrow warp at (2, 1) into the opening (2, 2); the rock
    # either side of it, (1, 2) and (3, 2), has the cells (1, 1) and (3, 1) one walks on in front of it.
    m = dict(cave_exit_map(), tiles=['XXXXX', 'X...X', 'XXXXX'], cells=[0x50 | 1 << 10] * 15, behaviors=[0] * 15, warps=[dict(at=[2, 1], map='x', to=[0, 0])])
    m['behaviors'][1 * 5 + 2] = 0x65
    assert r.mouth_ways(m) == [((2, 2), (0, 1))] and r.jamb_fronts(m, (2, 2), (0, 1)) == [(3, 1), (1, 1)]
    mouth = [-0.5, 4.5, -0.5, 2.5]
    assert r.filler_boxes(m, [mouth]) == [[1.5, 2.5, 1.5, 2.5], [0.5, 1.5, 0.5, 1.5], [2.5, 3.5, 0.5, 1.5]]
    for jamb, front in (((1, 2), (1, 1)), ((3, 2), (3, 1))):
        x, z, size = r.bush_spot(jamb, r.filler_boxes(m, [mouth]), cave=True)
        assert size == 1.0 and r.box_gap(x, z, [front[0] - 0.5, front[0] + 0.5, front[1] - 0.5, front[1] + 0.5]) >= r.CAVE_BUSH_REACH - 1e-9
        assert r.box_gap(x, z, [1.5, 2.5, 1.5, 2.5]) >= r.CAVE_BUSH_REACH - 1e-9, 'clear of the opening'
    x, z, size = r.bush_spot((1, 2), [[1.5, 2.5, 1.5, 2.5]], cave=True)
    assert z - r.CAVE_BUSH_REACH * size < 1.5 - 0.1, 'the opening alone leaves the crown 0.2 into (1, 1)'

def test_a_lets_go_tree_nearby_means_no_kit_tree():
    m = made_up_map()
    blocked, _ = r.blocked_lists(m, r.kit_cover(m, lg_trees=[(0.5, 0.5)]))
    assert [b['tile'] for b in blocked] == [[0, 0], [1, 0], [3, 0]]


def test_triangle_cover_counts_samples_inside_it():
    full = r.tri_samples([(-0.5, 1, -0.5), (0.5, 1, -0.5), (0.5, 1, 0.5)]) | r.tri_samples([(-0.5, 1, -0.5), (0.5, 1, 0.5), (-0.5, 1, 0.5)])
    assert r.share_by_tile(full) == {(0, 0): 1.0}


def test_door_parts_are_connected_pieces():
    tris = [('/x/inndoor/m', [(1, 0, 1), (1.2, 0, 1), (1, 0, 1.2)]), ('/x/inndoor/m', [(5, 0, 5), (5.2, 0, 5), (5, 0, 5.2)]),
            ('/x/house', [(9, 0, 9), (9, 0, 9), (9, 0, 9)])]
    parts = sorted(r.door_parts(tris))
    assert len(parts) == 2 and abs(parts[0][0] - 1.07) < 0.01 and abs(parts[1][1] - 5.07) < 0.01


def test_trees_are_the_imports_and_only_on_blocked_cells():
    m = made_up_map()
    m['tree_metatiles'] = [0x0e, 0x288]
    assert r.is_tree(m, 0x0e) and r.is_tree(m, 0x288) and not r.is_tree(m, 0x2aa)
    del m['tree_metatiles']
    assert r.is_tree(m, 0x2aa) and not r.is_tree(m, 0x288), 'an older import: the old list'
    # A block of tree metatiles all open gets no tree.
    o = dict(id='o', tiles=['..', '..'], cells=[TREE] * 4, behaviors=[0] * 4, props=[], warps=[], connections=[], indoor=False)
    assert r.tree_spot(o, 0, 0, False) is None and r.tree_spot(o, 0, 0, True) is None


def test_kit_doors_stand_on_the_face_one_walks_through():
    # 3 x 3: a building row on top. (1, 0): FireRed's door (entered walking north); (0, 1): an open tile with a south
    # arrow warp; (2, 1): an open doorway against the building to its north.
    tiles = ['XXX', '...', '...']
    m = dict(id='t', tiles=tiles, cells=[1 << 10] * 3 + [1] * 6, behaviors=[0, r.MB_WARP_DOOR, 0, 0x65, 0, 0x60, 0, 0, 0],
             props=[], connections=[], indoor=False,
             warps=[dict(at=[1, 0], map='in', to=[1, 0]), dict(at=[0, 1], map='in', to=[0, 1]), dict(at=[2, 1], map='in', to=[2, 1]),
                    dict(at=[1, 2], map='out', to=[0, 0])])
    maps = {'in': dict(indoor=True), 'out': dict(indoor=False)}
    rows = {tuple(d['tile']): d for d in r.kit_doors(m, maps)}
    assert set(rows) == {(1, 0), (0, 1), (2, 1)}, 'only ways into buildings'
    assert rows[(1, 0)]['face'] == [1, 0.5] and rows[(1, 0)]['door']
    assert rows[(0, 1)]['into'] == [0, 1] and rows[(0, 1)]['face'] == [0, 0.5] and not rows[(0, 1)]['door']
    assert rows[(2, 1)]['into'] == [0, -1] and rows[(2, 1)]['face'] == [2, 1.5]
    # Under a house prop the building draws its own door.
    m['props'] = [dict(kind='house', at=[0, 0], size=[3, 1])]
    assert (1, 0) not in {tuple(d['tile']) for d in r.kit_doors(m, maps)}


def test_an_open_entry_tile_gets_walls_on_its_free_sides():
    # The same made-up map as world_fill.rs: open entry tiles (1, 1) and (2, 1) walked into southward, open ground at
    # (0, 1), a blocked cell at (3, 1): one wall, on (1, 1)'s west face.
    tiles = ['....', '...X', 'XXXX']
    beh = [0] * 12
    beh[5] = beh[6] = 0x65
    m = dict(id='t', tiles=tiles, cells=[1] * 7 + [1 << 10] * 5, behaviors=beh, props=[], connections=[], indoor=False,
             warps=[dict(at=[1, 1], map='in', to=[4, 1]), dict(at=[2, 1], map='in', to=[4, 1])])
    rows = r.kit_doors(m, {'in': dict(indoor=True)})
    walls = r.porch_walls(m, rows)
    assert walls == [((1, 1), (-1, 0))]
    assert r.free_faces(m, rows, walls) == []
    assert r.free_faces(m, rows, []) == [dict(tile=[1, 1], side=[-1, 0])]


def test_warps_to_one_place_side_by_side_are_one_doorway():
    # The same made-up map as world_fill.rs (WR-17): an open arrow tile (1, 0) one enters by and blocked tiles (0, 1),
    # (2, 1) one arrives on, all to one place: one row on (1, 0). (4, 1), two tiles off, is a doorway of its own.
    tiles = ['.....', 'XXXXX']
    beh = [0] * 10
    beh[1] = 0x65
    to = [2, 1]
    m = dict(id='t', tiles=tiles, cells=[1] * 5 + [1 << 10] * 5, behaviors=beh, props=[], connections=[], indoor=False,
             warps=[dict(at=[0, 1], map='in', to=to), dict(at=[1, 0], map='in', to=to), dict(at=[2, 1], map='in', to=to),
                    dict(at=[4, 1], map='in', to=to)])
    rows = r.kit_doors(m, {'in': dict(indoor=True)})
    assert [(d['tile'], d['span'], d['face']) for d in rows] == [([1, 0], [[1, 0]], [1, -0.5]), ([4, 1], [[4, 1]], [4, 0.5])]
    assert rows[0]['members'] == [[0, 1], [1, 0], [2, 1]]


def quad(x0, z0, x1, z1, y):
    """Two triangles covering the world rectangle x0..x1, z0..z1 (cell x spans x-0.5..x+0.5) at height y."""
    return [[(x0, y, z0), (x1, y, z0), (x1, y, z1)], [(x0, y, z0), (x1, y, z1), (x0, y, z1)]]


def test_census_finds_water_under_walking_land_over_water_double_water_and_bare_ground():
    # 4 x 1 cells: x 0 walkable with sea over it (A); x 1 FireRed water with planks over it (D); x 2 FireRed water under two seas (E);
    # x 3 walkable with nothing drawn (F).
    m = dict(id='t', tiles=['.WW.'], cells=[1] * 4, behaviors=[0] * 4, props=[], warps=[], connections=[], indoor=False)
    mats = []
    for tri in quad(-0.5, -0.5, 0.5, 0.5, -0.5):
        mats.append((0, '/sea', 'sea_00', tri))
    for tri in quad(0.5, -0.5, 1.5, 0.5, 0.0):
        mats.append((0, '/plank', 'roadbrige01_area09', tri))
    for tri in quad(1.5, -0.5, 2.5, 0.5, -0.5):
        mats.append((0, '/sea', 'sea_00', tri))
        mats.append((1, '/sea', 'sea_00', tri))
    c = r.census(m, mats)
    assert [g['first'] for g in c['A']] == [[0, 0]]
    assert [g['first'] for g in c['D']] == [[1, 0]]
    assert [g['first'] for g in c['E']] == [[2, 0]]
    assert [g['first'] for g in c['F']] == [[3, 0]]
    # Two cells touching make one group.
    m2 = dict(m, tiles=['..WW'])
    both = r.census(m2, [(0, '/sea', 'sea_00', t) for t in quad(-0.5, -0.5, 1.5, 0.5, -0.5)])
    assert [(g['first'], g['cells']) for g in both['A']] == [([0, 0], 2)]


def test_seams_from_per_map_gaps_match_seams_over_every_maps_triangles():
    # pc-memory-spikes-1207: main() measures each map's edge gaps (edge_gaps) while that map's triangles are read and lets them go,
    # instead of holding every map's triangles for the seams. Four maps: a, 3 x 2 with Let's Go ground, one strip per cell column
    # (x 0 reaches z 1.2, x 1 reaches 1.5, x 2 reaches 1.4 and x 2.4: 0.3, 0 and 0.1 short of the bottom edge at z 1.5; 0.1 short of
    # the right edge at x 2.5); b below a (FireRed ground, offset 0); d right of a with offset 1 (only a's row z 1 meets d's row 0);
    # an indoor c above a (no seam). The connections back from b and d to a are the same seams and are not measured twice.
    def plain(i, w, h, indoor=False, connections=()):
        return dict(id=i, tiles=['.' * w] * h, cells=[1] * (w * h), behaviors=[0] * (w * h), props=[], warps=[],
                    connections=list(connections), indoor=indoor)
    maps = {'a': plain('a', 3, 2, connections=[dict(map='b', direction='down', offset=0), dict(map='c', direction='up', offset=0),
                                               dict(map='d', direction='right', offset=1)]),
            'b': plain('b', 4, 2, connections=[dict(map='a', direction='up', offset=0)]),
            'c': plain('c', 3, 2, indoor=True),
            'd': plain('d', 2, 2, connections=[dict(map='a', direction='left', offset=-1)])}
    scenery = {'a': dict(scenes=[])}
    strips = quad(-0.4, -0.5, 0.4, 1.2, 0.0) + quad(0.6, -0.5, 1.4, 1.5, 0.0) + quad(1.6, -0.5, 2.4, 1.4, 0.0)
    tris_all = {'a': [('/ground', tri) for tri in strips]}
    heights_of = {i: r.Flat(0.0) for i in maps}
    order = ['a', 'b', 'c', 'd']
    old_plan = []
    for i in order:  # the old main()'s seam loop
        for c in maps[i]['connections']:
            j = c['map']
            if j not in maps or maps[j]['indoor'] or (j, i) in [(s[0], s[1]) for s in old_plan]:
                continue
            old_plan.append((i, j, c))
    plan = r.seam_plan(order, maps)
    assert plan == old_plan == [('a', 'b', maps['a']['connections'][0]), ('a', 'd', maps['a']['connections'][2])]
    asked = r.seam_queries(plan, maps)
    gaps = {}
    for i in order:  # each map with only its own triangles, as main() reads them
        gaps.update(r.edge_gaps(maps[i], asked.get(i, ()), {i: tris_all[i]} if i in tris_all else {}, scenery, heights_of[i]))
    old = [r.seam(maps[i], maps[j], c, heights_of, lambda m, cell, d: r.own_ground_gap(m, cell, d, tris_all, scenery, heights_of[m['id']]),
                  scenery) for i, j, c in plan]
    new = [r.seam(maps[i], maps[j], c, heights_of, lambda m, cell, d: gaps[(m['id'], cell, d)], scenery) for i, j, c in plan]
    assert new == old
    assert [(row['a_tile'], row['b_tile'], row['gap']) for row in new[0]['rows']] == [([0, 1], [0, 0], 0.3), ([1, 1], [1, 0], 0.0), ([2, 1], [2, 0], 0.1)]
    assert [(row['a_tile'], row['b_tile'], row['gap']) for row in new[1]['rows']] == [([2, 1], [0, 0], 0.1)]


def ledge_map(map_type):
    # One row, three cells; the ledge at x 1 is jumped east (MB_JUMP_EAST, 0x38).
    return dict(id='t', tiles=['.L.'], behaviors=[0, 0x38, 0], map_type=map_type)


def stepped_by_report(map_type, row):
    # The ground is two samples a cell (res 2), two rows; the report asks the importer's own ledge rule.
    heights = r.Heights(dict(res=2, grid=[row, row]))
    out = r.ledges(ledge_map(map_type), heights, True)
    assert [x['tile'] for x in out] == [[1, 0]]
    return out[0]['stepped']


def test_a_ledge_is_stepped_by_the_ledge_rule_not_a_number_of_the_reports():
    import ledge_rule      # the module the importer's ledge rule lives in (test_stage2_rules.py checks the importer calls this one)
    cases = [
        ('MAP_TYPE_ROUTE', [3, 3, 2.5, 2.5, 2, 2], True),      # the ground falls across the whole jump
        ('MAP_TYPE_ROUTE', [1, 1, 1, 1, 1, 1], False),         # flat: no ledge in the ground
        ('MAP_TYPE_ROUTE', [2, 2, 1, 1, 1, 1], False),         # a fall before the cell's middle: only a town reads it as the model's own step
        ('MAP_TYPE_TOWN', [2, 2, 1, 1, 1, 1], True),           # a town: the model's own ledge (model_steps)
        ('MAP_TYPE_TOWN', [1, 1, 1, 1, 1, 1], False),
        ('MAP_TYPE_TOWN', [2.0, 2.0, 1.9, 1.9, 1.8, 1.8], True),   # a small fall in a town is still the model's own ledge: no cut-off
    ]
    for map_type, row, want in cases:
        assert stepped_by_report(map_type, row) == want, (map_type, row)
        grid = [row, row]
        rule = ledge_rule.ledge_stepped(2, grid, 1, 0, (1, 0)) or (map_type == 'MAP_TYPE_TOWN' and ledge_rule.model_steps(grid, 2, 1, 0, (1, 0)))
        assert stepped_by_report(map_type, row) == rule



def test_a_way_out_to_the_open_is_its_path_up_to_the_first_thing():
    # BUG-c4a18854, the same made-up map as world_fill.rs a_way_out_to_the_open_is_its_path_up_to_the_first_thing: warps south on row 0,
    # (1, 0) and (2, 0) to the open, (3, 0) into a building; (1, 0)'s path stops at the tree at (1, 3), (2, 0)'s runs to the map's edge.
    cells = [1, 1, 1, 1, 1, 1, 219, 220, 1, 1, 1, 219, 220, 1, 1, 1, TREE, 220, 1, 1, 1, 1, 220, 1, 1]
    beh = [0] * 25
    beh[1] = beh[2] = beh[3] = 0x65
    warps = [dict(at=[x, 0], map='next', to=[0, 0], to_indoor=x == 3) for x in (1, 2, 3)]
    m = dict(id='p', tiles=['.....', '.XXXX', '.XXXX', '.XXXX', '.XXXX'], cells=cells, behaviors=beh, props=[], warps=warps, connections=[],
             indoor=False, map_type='MAP_TYPE_ROUTE', stone_metatiles=[], bush_metatiles=[], fence_metatiles=[], tree_metatiles=[TREE], signs=[])
    assert r.path_out(m) == {(1, 1), (1, 2), (2, 1), (2, 2), (2, 3), (2, 4)}
    assert not r.kit_covers(m, 2, 1, ()) and r.kit_covers(m, 3, 1, ())
    assert r.path_out(dict(m, map_type='MAP_TYPE_UNDERGROUND')) == set()


if __name__ == '__main__':
    for n, f in list(globals().items()):
        if n.startswith('test_'):
            f()
    print('ok')
