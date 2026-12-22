import cave_plan


def cave():
    """A fall 3 wide and 4 high between two walls, water above and below it."""
    tiles = ['XXXXXXX', 'X.....X', 'XXWWWXX', 'XX...XX', 'XX...XX', 'XX...XX', 'XX...XX', 'XXWWWXX', 'X.....X', 'XXXXXXX']
    behaviors = [0x13 if 3 <= z <= 6 and 2 <= x <= 4 else 0 for z in range(10) for x in range(7)]
    return dict(id='made', tiles=tiles, behaviors=behaviors)


def test_a_fall_3_wide_and_4_high_parts_two_levels_with_terraces_beside_it():
    """BUG-323b9b2b: Icefall Cave's entrance drew a flat channel where FireRed has a waterfall."""
    fm = cave()
    plans = cave_plan.falls(fm)
    assert len(plans) == 1 and len(plans[0]['cells']) == 12 and plans[0]['head'] == 4 * cave_plan.FALL_ROW and (1, 1) in plans[0]['upper']
    assert (1, 8) not in plans[0]['upper']
    top = {c: (0.0, 0.0) for c in [(1, 1), (1, 8)]}
    lifted = cave_plan.raised(dict(top=top), plans)['top']
    assert lifted[(1, 1)] == (2.0, 2.0) and lifted[(1, 8)] == (0.0, 0.0) and top[(1, 1)] == (0.0, 0.0)
    grid = cave_plan.fall_heights(fm, [[0.0] * 28 for _ in range(40)], plans, res=4)
    sheet = [grid[j][3 * 4] for j in range(3 * 4, 7 * 4)]
    assert sheet == sorted(sheet, reverse=True) and sheet[0] > 1.8 and sheet[-1] < 0.2, sheet
    assert [grid[z * 4][0] for z in (3, 4, 5, 6)] == [2.0, 1.5, 1.0, 0.5], 'one terrace a row'


def test_a_fall_one_walks_round_raises_nothing():
    fm = cave()
    fm['tiles'] = ['.' * 7] * 10
    assert cave_plan.falls(fm) == []
