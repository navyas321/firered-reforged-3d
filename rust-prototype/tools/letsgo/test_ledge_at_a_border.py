"""route17-18-kerb-133 (BUG-445face1): a ledge one cell before a map's edge drops the ground to that edge. The blend-out to the old ground
climbed back half a ledge in the map's last half cell, and the next map met it: a kerb across the road. Made-up map, Route 17's numbers."""
import import_letsgo_field as ilf

RES = 4


def road(rows, behaviour, connections):
    w = len(rows[0])
    return dict(id='made_up_road', tiles=rows, cells=[0] * (w * len(rows)), behaviors=[behaviour if ch == 'L' else 0 for row in rows for ch in row],
                connections=connections, warps=[], props=[], map_type='MAP_TYPE_ROUTE')


def walk_down(connections):
    south = next(b for b, d in ilf.LEDGE_DROPS.items() if d == (0, 1))
    fm = road(['....', '....', 'LLLL', '....'], south, connections)
    grid = [[0.279] * (4 * RES) for _ in range(4 * RES)]
    ilf.ledge_ground(fm, grid, RES, log=lambda *a: None)
    return [grid[j][6] for j in range(3 * RES, 4 * RES)]


def test_the_ground_past_a_ledge_runs_low_to_the_next_map():
    assert walk_down([dict(direction='down', map='next', offset=0)]) == [round(0.279 - ilf.LEDGE_STEP, 3)] * RES


def test_a_ledge_at_a_maps_edge_with_no_map_beyond_keeps_its_blend():
    assert walk_down([])[-1] > 0.279 - ilf.LEDGE_STEP + 0.1


def test_a_ledge_cell_between_two_built_ones_is_no_gap(monkeypatch):
    """Review of #1702, 5: the model already steps the middle cell of `LLL`; a ledge cell counts as walked, so it was taken for a way through and made a ramp."""
    south = next(b for b, d in ilf.LEDGE_DROPS.items() if d == (0, 1))
    fm = road(['.....', '.....', '.LLL.', '.....', '.....'], south, [])
    monkeypatch.setattr(ilf, 'ledge_stepped', lambda res, grid, x, z, d, least=0.0: x == 2)
    monkeypatch.setattr(ilf, 'ledge_edge_falls', lambda res, grid, x, z, d, least=0.0: x == 2)
    monkeypatch.setattr(ilf, 'ledge_step_off_the_face', lambda *a: False)
    flat = [[0.0] * (5 * RES) for _ in range(5 * RES)]
    grid = [row[:] for row in flat]
    assert ilf.ledge_ground(fm, grid, RES, log=lambda *a: None) == 2
    middle = [grid[j][2 * RES + RES // 2] for j in range(2 * RES, 3 * RES)]
    assert middle != [round(-ilf.LEDGE_STEP * min(1.0, max(0.0, (j + 0.5) / RES - 0.5 + 0.5)), 3) for j in range(RES)], 'the gap ramp: %s' % middle
