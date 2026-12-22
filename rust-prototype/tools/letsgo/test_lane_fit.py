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


def route17_cross_rows():
    """FireRed's Route 17 as the layout has it (rows 0-8, the east step on row 9, the wide road, the wall on row 137, the narrow road) (a 24-wide map): the east rail steps from x 15 to x 22 on row 9, and
    row 137 is a wall across with two gaps between the wide road and the narrow one."""
    wide = 'WX' + '.' * 20 + 'XW'
    tiles = ['WX' + '.' * 13 + 'X' + 'W' * 8] * 9 + ['WX' + '.' * 13 + 'X' * 8 + 'W'] + [wide] * 127
    tiles += ['WXXXXXXX...XXX...XXXXXXW'] + ['WWWWWWWX.........XWWWWWW'] * 3
    assert len(tiles) == 141 and all(len(r) == 24 for r in tiles)
    return dict(tiles=tiles, behaviors=[0] * (24 * 141))


# the rail cells the model's two straight fence lines leave bare: the east step on row 9 and the wall across on row 137
CROSS = {(x, 9) for x in range(16, 23)} | {(x, 137) for x in list(range(1, 7)) + [11, 12, 13] + list(range(18, 23))}


def census_of(filled, fenced=None):
    """(the REPORT lines lane_census returns, the log lines): a map of its own, with no cell let off by name."""
    import import_letsgo_field as ilf
    fm = route17_cross_rows()
    rails = lane_fit.rail_cells(fm, lane_fit.rides)
    assert CROSS <= rails, sorted(CROSS - rails)
    fm['rails'] = rails
    table = lane_fit.rail_table(fm, area_rules.walkable)
    holes = [['0'] * 24 for _ in range(141)]
    lines = []
    report = ilf.lane_census('lane_test', fm, {z: (a, b) for z, (a, b) in table.items()}, rails - CROSS if fenced is None else fenced, holes, 1,
                             lines.append, filled=filled)
    return report, lines


def test_a_rail_cell_the_model_leaves_bare_counts_when_a_fence_fill_is_written_on_it():
    # Route 17: 21 rail cells (row 9 x 16-22, row 137 x 1-6, 11-13, 18-22) have no fence piece of the model; LOOK-route17-sparse 4.3 gives them
    # the fence fill, and the census counts what is written
    report, lines = census_of(filled=set(CROSS))
    assert report == [] and not any('REPORT' in line for line in lines), lines
    n = len(lane_fit.rail_cells(route17_cross_rows(), lane_fit.rides))
    assert f'rail cells {n}, with a fence {n}' in lines[0], lines[0]


def test_the_fence_plans_runs_count_as_fence_on_the_rails_and_a_run_with_no_donor_still_stops():
    # fences-one-rule replaced the lane's fences with made runs and no fill is made on them: the census must count the plan's cells, or it stops
    # Route 17 with a fence standing on every rail cell (the line's map run at 476b6479ef)
    import pytest
    import fence_apply
    import fence_plan
    import import_letsgo_field as ilf
    fm = route17_cross_rows()
    rails = lane_fit.rail_cells(fm, lane_fit.rides)
    plan = fence_plan.fence_plan(fm, [], lambda x, z: 0.0, cells=rails)

    def heights_of(chosen):
        heights = dict(cover=[[0.0] * 24 for _ in range(141)], fill=[])
        fence_apply.claim(heights, {}, fence_apply.covered(plan, chosen))
        return heights

    every = heights_of({i: None for i, r in enumerate(plan['runs']) if r['source'] == 'made'})
    report, lines = census_of(filled=ilf.lane_fence_drawn(every), fenced=set())
    assert report == [] and f'rail cells {len(rails)}, with a fence {len(rails)}' in lines[0], lines
    with pytest.raises(RuntimeError, match='rail cell\\(s\\) with no fence'):
        census_of(filled=ilf.lane_fence_drawn(heights_of({})), fenced=set())
    assert 'filled=lane_fence_drawn(heights),' in open(ilf.__file__, encoding='utf-8').read()


def test_the_census_stops_and_names_the_faulty_cells():
    # a rail cell with neither a model fence nor a fence fill is SAID (named, counted, prefixed) and stops the import
    import pytest
    with pytest.raises(RuntimeError, match=r"lane_test: the lane census failed: 1 rail cell\(s\) with no fence \[\[16, 9\]\]"):
        census_of(filled=CROSS - {(16, 9)})
    with pytest.raises(RuntimeError, match=r"lane_test: the lane census failed: 21 rail cell"):
        census_of(filled=set())
    # a lane cell the model has no ground under stops it too, and the fit line prints first
    import import_letsgo_field as ilf
    fm = route17_cross_rows()
    fm['rails'] = lane_fit.rail_cells(fm, lane_fit.rides)
    table = lane_fit.rail_table(fm, area_rules.walkable)
    holes = [['0'] * 24 for _ in range(141)]
    holes[70][11] = '1'
    log = []
    with pytest.raises(RuntimeError, match=r"1 lane cell\(s\) with no Let's Go ground \[\[11, 70\]\]"):
        ilf.lane_census('lane_test', fm, table, fm['rails'], holes, 1, log.append)
    assert log[0].startswith('lane_test: lane fit:') and log[1].startswith('lane_test: lane census REPORT')


def test_a_lane_cell_a_ground_rule_cut_is_no_missing_ground_and_a_cell_with_none_still_is():
    # line-import-route17: rules W (walk holes) and D (cut mark) made holes the game draws on 234 lane cells that have Let's Go ground; the census
    # counted every hole as "no ground" and stopped the release's import at Route 17. A sample the model has no ground under is still a miss.
    import pytest
    import import_letsgo_field as ilf
    fm = route17_cross_rows()
    fm['rails'] = lane_fit.rail_cells(fm, lane_fit.rides)
    table = lane_fit.rail_table(fm, area_rules.walkable)
    holes = [['0'] * 24 for _ in range(141)]
    holes[70][11] = '1'
    holes[72][12] = '1'
    assert ilf.lane_census('lane_test', fm, table, fm['rails'], holes, 1, lambda *_: None, drawn={(11, 70), (12, 72)}) == []
    with pytest.raises(RuntimeError, match=r"1 lane cell\(s\) with no Let's Go ground \[\[12, 72\]\]"):
        ilf.lane_census('lane_test', fm, table, fm['rails'], holes, 1, lambda *_: None, drawn={(11, 70)})


def test_a_cell_let_off_by_name_is_still_stale_when_it_is_no_hole_of_the_map_at_all():
    # the let-off cells are still holes of the map when a ground rule cut some of their samples (Route 17's end rows): not stale; with no hole there, stale
    import pytest
    import import_letsgo_field as ilf
    fm = route17_cross_rows()
    fm['rails'] = lane_fit.rail_cells(fm, lane_fit.rides)
    table = lane_fit.rail_table(fm, area_rules.walkable)
    saved = dict(ilf.MAPS.get('lane_test', {}))
    ilf.MAPS['lane_test'] = {'lane_no_ground': {(11, 70): 'measured'}}
    try:
        holes = [['0'] * 24 for _ in range(141)]
        holes[70][11] = '1'
        assert ilf.lane_census('lane_test', fm, table, fm['rails'], holes, 1, lambda *_: None, drawn={(11, 70)}) == []     # cut by a rule: still a hole, not stale
        said = []      # 12-21: a name too many is said in the log and stops nothing: it takes no ground away, and it stopped the 1.3.0 import (a player's update too)
        report = ilf.lane_census('lane_test', fm, table, fm['rails'], [['0'] * 24 for _ in range(141)], 1, said.append)
        assert len(report) == 1 and '1 cell(s) let off in MAPS that do not miss' in report[0]
        assert any('lane census REPORT' in line and 'do not miss' in line for line in said)
    finally:
        ilf.MAPS.pop('lane_test', None)
        if saved:
            ilf.MAPS['lane_test'] = saved


def test_ground_the_model_lacks_is_never_a_ground_rule_s_cut():
    import import_letsgo_field as ilf
    model_hole = [[False, True], [False, False]]      # sample (1, 0) the model has no ground under (md['holes'][j][i])
    md = {'holes': model_hole}
    marked = [[True, True], [False, True]]            # rule D's marked samples
    assert ilf.ground_cut_holes([md], marked, {(0, 1)}) == {(0, 0), (1, 1), (0, 1)}      # (1, 0) is the model's own hole: not listed
    assert ilf.ground_cut_holes([md, {'holes': [[False] * 2] * 2}], marked, set()) == {(0, 0), (1, 1)}


def test_the_lane_maps_are_named_from_the_source_data_and_each_is_censused_with_the_cut_holes_set_apart():
    # the maps that carry a lane (Route 17 alone: Route 16 and Route 18 have none) and the census call every one of them goes through
    import import_letsgo_field as ilf
    lanes = sorted(m for m, v in ilf.MAPS.items() if v.get('lane'))
    assert lanes == ['route17'], lanes
    assert all('lane_no_ground' in ilf.MAPS[m] for m in lanes)
    src = open(ilf.__file__, encoding='utf-8').read()
    assert src.count('lane_census(mid, fm, lane[') == 1 and 'drawn=ground_cut_holes(md_list, mark_holes, walk_holes)' in src


def test_route17_names_exactly_the_cells_its_real_files_miss():
    # v0.19.4's report on the real files: 2 rail cells and 147 lane cells (126 since #1428), each let off by name with its reason; a cell named that does not miss is a fault
    import import_letsgo_field as ilf
    row = ilf.MAPS['route17']
    assert sorted(row['lane_no_fence']) == [(6, 137), (18, 137)]
    # 12-21: 21 cells of rows 2 and 3 are off the list: Let's Go's own paving covers their samples (#1428), so they are no hole
    ends = {(x, z) for z in range(2) for x in range(2, 15)} | {(x, 2) for x in range(10, 15)} | {(x, 158) for x in (8, 9, 10, 11, 13, 14, 15, 16)} | {(x, 159) for x in range(8, 17)}
    strip = {(x, z) for z in (68, 83) for x in (10, 11)} | {(x, z) for z in (69, 70, 71, 74, 75, 76, 77, 80, 81, 82, 86, 87, 88, 89) for x in (10, 11, 12)}
    strip |= {(x, z) for z in (72, 73, 78, 79, 84, 85, 90, 91) for x in (10, 11, 12)}
    x17 = {(17, z) for z in (72, 73, 78, 79, 84, 85, 90, 91)}
    ground = row['lane_no_ground']
    assert set(ground) == ends | strip | x17 and (len(ends), len(strip), len(x17)) == (48, 70, 8)
    assert {c for c, why in ground.items() if why == ilf._R17_GROUND_END} == ends
    assert {c for c, why in ground.items() if why == ilf._R17_GROUND_STRIP} == strip
    assert {c for c, why in ground.items() if why == ilf._R17_GROUND_X17} == x17
    assert all(row['lane_no_fence'].values())
