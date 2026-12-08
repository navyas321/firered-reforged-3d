"""R17: the lane fit's pure functions (tools/letsgo/lane_fit.py)."""
import lane_fit
import area_rules


def lane_map(rows):
    return dict(tiles=rows)


def test_rails_per_row_follow_the_lane_and_a_cross_row_takes_the_next():
    rows = ['X.......X', 'X.......X', 'X.X.X.X.X', 'X.......X', 'XX.....XX', 'XX.....XX']
    t = lane_fit.rail_table(lane_map(rows), area_rules.walkable)
    assert t[0] == (0, 8) and t[1] == (0, 8)
    assert t[2] == (0, 8)            # no one longest run: the lane goes on as it was in the row before
    assert t[4] == (1, 7) and t[5] == (1, 7)


def test_rail_cells_touch_the_lane():
    rows = ['XXXXX', 'X...X', 'X...X', 'XXXXX']
    cells = lane_fit.rail_cells(lane_map(rows), area_rules.walkable)
    assert (0, 0) in cells and (4, 3) in cells and (2, 0) in cells
    assert len(cells) == 14


def test_move_stretches_between_the_lines_and_keeps_distance_outside():
    table = [(1, 21)] * 10
    x, z = lane_fit.move(7.5, 3.0, 7.5, 21.0, table, 0.0)
    assert (round(x, 3), z) == (1, 3.0)
    x, z = lane_fit.move(21.0, 3.0, 7.5, 21.0, table, 0.0)
    assert round(x, 3) == 21
    x, z = lane_fit.move(22.0, 3.0, 7.5, 21.0, table, 0.0)
    assert round(x, 3) == 22.0
    x, z = lane_fit.move(14.25, 3.2, 7.5, 21.0, table, -1.0)
    assert round(x, 3) == 11.0 and round(z, 3) == 2.2


def test_model_lines_are_the_two_busiest_fence_columns():
    fences = [dict(centre=(7.5, 0), bbox=(7.4 + 0.1 * (k % 2), 7.6 + 0.1 * (k % 2), k * 0.1, k * 0.1 + 0.1)) for k in range(200)] + \
             [dict(centre=(21.0, 0), bbox=(20.9, 21.1, k * 0.1, k * 0.1 + 0.1)) for k in range(200)]
    ground = [dict(bbox=(0, 30, 0, 20))]
    a, b = lane_fit.model_lines(fences, ground)
    assert abs(a - 7.5) <= lane_fit.QUARTER and abs(b - 21.0) <= lane_fit.QUARTER
    assert round(lane_fit.row_shift(ground, 21), 3) == 0.0


def test_the_lane_is_the_corridor_of_runs_that_join_row_to_row():
    # a separate walkable pocket far to the side, longer than the lane in its row's neighbour, is not the lane
    rows = ['X.......X..', 'X.......X..', 'X.......X..', 'XX.....XX..']
    t = lane_fit.rail_table(lane_map(rows), area_rules.walkable)
    assert t == [(0, 8), (0, 8), (0, 8), (1, 7)]
    # no walkable cell at all: the flag is wrong, said aloud
    try:
        lane_fit.rail_table(lane_map(['XXX', 'XXX']), area_rules.walkable)
        assert False
    except ValueError:
        pass


def test_the_second_line_is_the_busiest_of_the_parts_that_are_not_the_first():
    first = [dict(bbox=(7.4, 7.6, 0, 0.1)) for _ in range(100)] + [dict(bbox=(7.9, 8.1, 0, 0.1)) for _ in range(5)]   # (a few of its pieces stand a little off)
    second = [dict(bbox=(20.9, 21.1, 0, 0.1)) for _ in range(40)]
    a, b = lane_fit.model_lines(first + second, [dict(bbox=(0, 30, 0, 20))])
    assert abs(a - 7.5) <= lane_fit.QUARTER and abs(b - 21.0) <= lane_fit.QUARTER

