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
    assert t == [(0, 8), (0, 8), (0, 8), (0, 8), (1, 7), (1, 7)]


def test_route_17s_wall_with_two_gaps_keeps_the_lane_from_gap_to_gap():
    # FireRed's Route 17 row 137 ('WXXXXXXX...XXX...XXXXXXW') between the wide road and the narrow one
    rows = ['WX....................XW', 'WXXXXXXX...XXX...XXXXXXW', 'WWWWWWWX.........XWWWWWW']
    t = lane_fit.rail_table(lane_map(rows), area_rules.walkable)
    assert t == [(1, 22), (7, 17), (7, 17)]


def test_rail_cells_touch_the_lane():
    rows = ['XXXXX', 'X...X', 'X...X', 'XXXXX']
    cells = lane_fit.rail_cells(lane_map(rows), area_rules.walkable)
    assert (0, 0) in cells and (4, 3) in cells and (2, 0) in cells
    assert len(cells) == 14


def test_a_pocket_beside_the_lane_is_not_the_lane():
    rows = ['X.......X..', 'X.......X..', 'X.......X..', 'XX.....XX..']
    t = lane_fit.rail_table(lane_map(rows), area_rules.walkable)
    assert t == [(0, 8), (0, 8), (0, 8), (1, 7)]


def test_a_row_the_lane_cannot_go_through_or_with_no_rail_stops_the_fit():
    assert raises(lambda: lane_fit.rail_table(lane_map(['XXX', 'XXX']), area_rules.walkable)) == 'a lane map needs a row with walkable cells'
    assert raises(lambda: lane_fit.rail_table(lane_map(['X...X', 'XXXXX', 'X...X']), area_rules.walkable)) == \
        'row 1: no walkable run touches the lane of the row before (1..3)'
    assert raises(lambda: lane_fit.rail_table(lane_map(['X...X', '.....']), area_rules.walkable)) == \
        'row 1: the lane 0..4 reaches the side of the map, where FireRed has no rail'


def test_the_road_is_laid_end_to_end_on_the_rows():
    ground = [dict(bbox=(0, 30, 20.0, 100.0)), dict(bbox=(0, 30, 40.0, 180.0))]
    length = lane_fit.length_fit(ground)
    assert length == (20.0, 180.0)
    assert lane_fit.laid(20.0, length, 160) == -0.5
    assert lane_fit.laid(180.0, length, 160) == 159.5
    assert lane_fit.laid(100.0, length, 160) == 79.5
    assert [lane_fit.row_of(z, 160) for z in (-0.5, -0.6, 0.49, 0.5, 159.5, 159.6)] == [0, None, 0, 1, 159, None]


def test_move_stretches_between_the_lines_and_keeps_distance_outside():
    table = [(1, 21)] * 10
    length = (0.0, 10.0)        # the model's z 0..10 on the ten rows: z goes to z - 0.5
    assert lane_fit.move(7.5, 3.0, 7.5, 21.0, table, length) == (1.0, 2.5)
    assert lane_fit.move(21.0, 3.0, 7.5, 21.0, table, length) == (21.0, 2.5)
    assert lane_fit.move(22.0, 3.0, 7.5, 21.0, table, length) == (22.0, 2.5)
    assert lane_fit.move(14.25, 3.0, 7.5, 21.0, table, length) == (11.0, 2.5)
    # past the map's end: no FireRed row, only z moves
    assert lane_fit.move(14.25, 10.5, 7.5, 21.0, table, length) == (14.25, 10.0)


def test_model_lines_are_the_two_centres_the_most_fence_parts_share():
    fences = [dict(bbox=(7.4, 7.6, k * 0.1, k * 0.1 + 0.1)) for k in range(200)] + \
             [dict(bbox=(20.9, 21.1, k * 0.1, k * 0.1 + 0.1)) for k in range(150)] + \
             [dict(bbox=(7.45, 7.45, 0, 0.1)) for _ in range(40)] + [dict(bbox=(7.5, 12.5, 3, 3.1)) for _ in range(16)]
    ground = [dict(bbox=(0, 30, 0, 20))]
    assert lane_fit.model_lines(fences, ground) == ((7.4 + 7.6) / 2, (20.9 + 21.1) / 2)


def test_model_lines_that_cannot_be_told_stop_the_fit():
    ground = [dict(bbox=(0, 30, 0, 20))]
    assert raises(lambda: lane_fit.model_lines([], ground)) == 'a lane map needs fence parts and ground parts in its model'
    assert raises(lambda: lane_fit.model_lines([dict(bbox=(7.0, 8.0, 0, 1))] * 3, ground)) == 'a lane map needs two fence lines in its model, it has one'
    tie = [dict(bbox=(7.0, 8.0, 0, 1))] * 5 + [dict(bbox=(20.0, 22.0, 0, 1))] * 3 + [dict(bbox=(30.0, 32.0, 0, 1))] * 3
    assert raises(lambda: lane_fit.model_lines(tie, ground)) == 'the fence lines cannot be told: x 7.5, 21.0 and 31.0 are each the centre of 3 parts'
