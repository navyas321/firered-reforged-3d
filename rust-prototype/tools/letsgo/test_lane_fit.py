"""R17: the lane fit's pure functions (tools/letsgo/lane_fit.py)."""
import lane_fit
import area_rules


def lane_map(rows):
    return dict(tiles=rows)


def raises(f):
    try:
        f()
    except ValueError as e:
        return str(e)
    raise AssertionError('no ValueError')


def test_a_rows_lane_is_every_run_touching_the_lane_before_from_the_first_to_the_last():
    rows = ['X.......X', 'X.......X', 'X.X.X.X.X', 'X.......X', 'XX.....XX', 'XX.....XX']
    t = lane_fit.rail_table(lane_map(rows), area_rules.walkable)
    # row 2's runs 1, 3, 5 and 7 all touch the lane above: its rails are the blocked cells outside the first and the last
    assert t == dict(enumerate([(0, 8), (0, 8), (0, 8), (0, 8), (1, 7), (1, 7)]))


def test_route_17s_wall_with_two_gaps_keeps_the_lane_from_gap_to_gap():
    # FireRed's Route 17 row 137 ('WXXXXXXX...XXX...XXXXXXW') between the wide road and the narrow one
    rows = ['WX....................XW', 'WXXXXXXX...XXX...XXXXXXW', 'WWWWWWWX.........XWWWWWW']
    t = lane_fit.rail_table(lane_map(rows), area_rules.walkable)
    assert t == {0: (1, 22), 1: (7, 17), 2: (7, 17)}


def test_the_lane_starts_at_its_longest_row_and_goes_on_into_the_maps_beyond():
    # row 1 holds the longest run: the walk goes down to row 2 and the map after's row (3), and up to row 0 and the map before's rows (-1, -2)
    rows = ['XX...XX', 'X.....X', 'XX....X']
    t = lane_fit.rail_table(lane_map(rows), area_rules.walkable, before=['XXX.XXX', 'XX..XXX'], after=['XXX.XXX'])
    assert t == {-2: (2, 4), -1: (1, 4), 0: (1, 5), 1: (0, 6), 2: (1, 6), 3: (2, 4)}


def test_rail_cells_touch_the_lane():
    rows = ['XXXXX', 'X...X', 'X...X', 'XXXXX']
    cells = lane_fit.rail_cells(lane_map(rows), area_rules.walkable)
    assert (0, 0) in cells and (4, 3) in cells and (2, 0) in cells
    assert len(cells) == 14


def test_water_by_its_behaviour_is_neither_lane_nor_rail():
    # Route 17's MB_CYCLING_ROAD_WATER (0x1B) cells have clear collision bits ('.') but are only surfed on: not ridden, and a blocked cell
    # that touches only them is no rail; the ocean ('W', MB_OCEAN_WATER 0x15) is never a rail either
    rows = ['WX..X..', 'WX..X..']
    fm = dict(tiles=rows, behaviors=[0x15, 0, 0xD0, 0xD0, 0, 0x1B, 0x1B] * 2)
    assert lane_fit.rides(fm, 2, 0) and not lane_fit.rides(fm, 5, 0) and not lane_fit.rides(fm, 0, 0)
    cells = lane_fit.rail_cells(fm, lane_fit.rides, keep_out=lambda x, z: rows[z][x] != 'X')
    assert cells == {(1, 0), (1, 1), (4, 0), (4, 1)}


def test_a_pocket_beside_the_lane_is_not_the_lane():
    rows = ['X.......X..', 'X.......X..', 'X.......X..', 'XX.....XX..']
    t = lane_fit.rail_table(lane_map(rows), area_rules.walkable)
    assert t == {0: (0, 8), 1: (0, 8), 2: (0, 8), 3: (1, 7)}


def test_a_row_the_lane_cannot_go_through_or_with_no_rail_stops_the_fit():
    assert raises(lambda: lane_fit.rail_table(lane_map(['XXX', 'XXX']), area_rules.walkable)) == 'a lane map needs a row with walkable cells'
    assert raises(lambda: lane_fit.rail_table(lane_map(['X...X', 'XXXXX', 'X...X']), area_rules.walkable)) == \
        'row 1: no walkable run touches the lane of the row before (1..3)'
    assert raises(lambda: lane_fit.rail_table(lane_map(['X...X', '.....']), area_rules.walkable)) == \
        'row 1: the lane 0..4 reaches the side of the map, where FireRed has no rail'
    assert raises(lambda: lane_fit.rail_table(lane_map(['X..X..X', 'XXX.XXX']), area_rules.walkable)) == \
        'row 0: the lane cannot start: runs [(1, 2), (4, 5)] are both the longest (2)'


def test_the_rows_beyond_are_the_connected_maps_in_the_lane_maps_columns():
    up = dict(map='n', direction='up', offset=-2)
    down = dict(map='s', direction='down', offset=1)
    maps = dict(n=dict(tiles=['abcdefgh', 'ABCDEFGH']), s=dict(tiles=['0123', '4567']))
    # column x of the lane map is column x - offset of the connected map (pokefirered src/fieldmap.c:202)
    assert lane_fit.ends(dict(id='lane', tiles=['X..X'] * 2, connections=[up]), maps) == (['cdef', 'CDEF'], [])
    assert raises(lambda: lane_fit.ends(dict(id='lane', tiles=['X..X'] * 2, connections=[up, down]), maps)) == \
        "lane: the lane's columns 0..3 are -1..2 of s, which has 4"


def test_the_road_is_laid_end_to_end_on_the_rows():
    ground = [dict(bbox=(0, 30, 20.0, 100.0)), dict(bbox=(0, 30, 40.0, 180.0))]
    length = lane_fit.length_fit(ground)
    assert length == (20.0, 180.0)
    assert lane_fit.laid(20.0, length, 160) == -0.5
    assert lane_fit.laid(180.0, length, 160) == 159.5
    assert lane_fit.laid(100.0, length, 160) == 79.5
    assert [lane_fit.row_of(z) for z in (-0.5, -0.6, 0.49, 0.5, 159.49, 159.5)] == [0, -1, 0, 1, 159, 160]


def test_move_stretches_between_the_lines_and_keeps_distance_outside():
    table = {r: (1, 21) for r in range(10)}
    table[10] = (5, 15)         # the row past the end: the map beyond's
    length = (0.0, 10.0)        # the model's z 0..10 on the ten rows: z goes to z - 0.5
    assert lane_fit.move(7.5, 3.0, 7.5, 21.0, table, length, 10) == (1.0, 2.5)
    assert lane_fit.move(21.0, 3.0, 7.5, 21.0, table, length, 10) == (21.0, 2.5)
    assert lane_fit.move(22.0, 3.0, 7.5, 21.0, table, length, 10) == (22.0, 2.5)
    assert lane_fit.move(14.25, 3.0, 7.5, 21.0, table, length, 10) == (11.0, 2.5)
    assert lane_fit.move(14.25, 10.5, 7.5, 21.0, table, length, 10) == (10.0, 10.0)


def test_model_lines_are_the_two_centres_the_most_fence_parts_share():
    fences = [dict(bbox=(7.4, 7.6, k * 0.1, k * 0.1 + 0.1)) for k in range(200)] + \
             [dict(bbox=(20.9, 21.1, k * 0.1, k * 0.1 + 0.1)) for k in range(150)] + \
             [dict(bbox=(7.45, 7.45, 0, 0.1)) for _ in range(40)] + [dict(bbox=(7.5, 12.5, 3, 3.1)) for _ in range(16)]
    ground = [dict(bbox=(0, 30, 0, 20))]
    assert lane_fit.model_lines(fences, ground) == ((7.4 + 7.6) / 2, (20.9 + 21.1) / 2)


def test_model_lines_that_cannot_be_told_stop_the_fit():
    ground = [dict(bbox=(0, 30, 0, 20))]
    assert raises(lambda: lane_fit.model_lines([], ground)) == 'a lane map needs fence parts and ground parts in its model'
    assert raises(lambda: lane_fit.model_lines([dict(bbox=(7.0, 8.0, 0, 1))], [])) == 'a lane map needs fence parts and ground parts in its model'
    assert raises(lambda: lane_fit.model_lines([dict(bbox=(7.0, 8.0, 0, 1))] * 3, ground)) == 'a lane map needs two fence lines in its model, it has one'
    tie = [dict(bbox=(7.0, 8.0, 0, 1))] * 5 + [dict(bbox=(20.0, 22.0, 0, 1))] * 3 + [dict(bbox=(30.0, 32.0, 0, 1))] * 3
    assert raises(lambda: lane_fit.model_lines(tie, ground)) == 'the fence lines cannot be told: x 7.5 is the centre of 5 parts, and x 21.0 and 31.0 of 3 each'


def test_fit_moves_a_made_up_model_onto_the_rails_ground_vertex_by_vertex_and_a_fence_whole():
    # A road 4 wide, 3 long (tiles), a fence line at x 1 and x 3 (one fence part each), fitted to a map 5 wide, 3 rows, rails at x 0 and x 4.
    fm = dict(id='lane', tiles=['X...X'] * 3, behaviors=[0] * 15, ends=([], ['X...X']))
    pos = [(0, 0, 0), (4, 0, 0), (4, 0, 3), (0, 0, 3),        # ground: component 0
           (0.9, 0, 1), (1.1, 0, 1), (1.0, 0.5, 2),           # the west fence: component 4
           (2.9, 0, 1), (3.1, 0, 1), (3.0, 0.5, 2)]           # the east fence: component 7
    mesh = dict(polys=[dict(faces=[0, 1, 2, 0, 2, 3]), dict(faces=[4, 5, 6]), dict(faces=[7, 8, 9])])
    m = dict(groups=[dict(mesh=0)], meshes=[mesh])
    aparts = [dict(key=(0, 0), kind='ground', bbox=(0, 4, 0, 3)), dict(key=(0, 4), kind='fence', bbox=(0.9, 1.1, 1, 2)),
              dict(key=(0, 7), kind='fence', bbox=(2.9, 3.1, 1, 2))]
    got, info = lane_fit.fit(m, (0.0, 0.0, 1.0), lambda mesh: (10, [pos]), fm, aparts, area_rules.walkable)
    assert (info['a'], info['b'], info['ends'], info['beyond']) == (1.0, 3.0, (0, 3), (0, 1))
    # the ground's vertices: z laid on the rows (z - 0.5), x outside the lines keeps its distance to the nearer rail
    assert got[0][:4] == [(-1.0, 0, -0.5), (5.0, 0, -0.5), (5.0, 0, 2.5), (-1.0, 0, 2.5)]
    # each fence moves whole onto its rail: the west one's middle x 1.0 to 0.0, the east one's 3.0 to 4.0, z - 0.5, shape and height kept
    near = lambda vs: [tuple(round(c, 9) for c in v) for v in vs]      # the fence's own vertices move by float sums
    assert near(got[0][4:7]) == [(-0.1, 0, 0.5), (0.1, 0, 0.5), (0.0, 0.5, 1.5)]
    assert near(got[0][7:10]) == [(3.9, 0, 0.5), (4.1, 0, 0.5), (4.0, 0.5, 1.5)]
