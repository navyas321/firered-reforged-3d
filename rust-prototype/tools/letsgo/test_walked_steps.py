"""walked-steps-one-level (Fuchsia's trench in front of the Center): a walked cell whose own ground drops more than 0.3 inside it, between a walked neighbour on its high level and
one on its low level, takes the level halfway between, so no step over 0.3 is left; a drop bigger than 0.7, a slope, stairs, a ledge, a cave are kept. Made-up cells: no game file.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_walked_steps.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wet_rules  # noqa: E402

HI, LO = 0.24, -0.25


def row(drop_at=3, n=6, drop=(HI, LO), inside=8):
    """One walked row of n cells: HI before the cell `drop_at`, LO after it; the cell itself has `inside` samples, half at HI and half at LO."""
    fm = dict(tiles=['.' * n], behaviors=[0] * n)
    level, samples = {}, {}
    for x in range(n):
        if x == drop_at:
            samples[(x, 0)] = [drop[0]] * (inside // 2) + [drop[1]] * (inside // 2)
        else:
            samples[(x, 0)] = [drop[0] if x < drop_at else drop[1]] * inside
        level[(x, 0)] = sum(samples[(x, 0)]) / inside
    return fm, samples, level, set(level)


def test_a_drop_inside_one_cell_is_spread_over_the_cell_and_leaves_no_step_over_the_limit():
    fm, samples, level, walk = row()
    got = wet_rules.drop_cells(fm, samples, level, walk)
    assert list(got) == [(3, 0)], got
    mid = got[(3, 0)][0]
    assert abs(mid - (HI + LO) / 2) < 1e-9
    assert HI - mid <= wet_rules.STEP_LIMIT and mid - LO <= wet_rules.STEP_LIMIT, 'each border is under the limit'


def test_a_drop_with_no_walked_neighbour_on_one_of_its_levels_is_kept():
    fm, samples, level, walk = row(drop_at=0)        # nothing on the high side
    assert wet_rules.drop_cells(fm, samples, level, walk) == {}
    fm, samples, level, walk = row(drop_at=5)        # nothing on the low side
    assert wet_rules.drop_cells(fm, samples, level, walk) == {}


def test_a_small_a_great_or_a_sloping_drop_is_kept():
    fm, samples, level, walk = row(drop=(HI, HI - 0.25))
    assert wet_rules.drop_cells(fm, samples, level, walk) == {}, 'under the limit'
    fm, samples, level, walk = row(drop=(HI + 0.6, LO))
    assert wet_rules.drop_cells(fm, samples, level, walk) == {}, 'a wall or a pit, over the longest'
    fm, samples, level, walk = row()
    samples[(3, 0)] = [HI - 0.06 * k for k in range(9)]       # a slope: no gap between its samples
    assert wet_rules.drop_cells(fm, samples, level, walk) == {}


def test_stairs_a_ledge_and_a_cave_are_kept():
    fm, samples, level, walk = row()
    fm['behaviors'][3] = 0x2A
    assert wet_rules.drop_cells(fm, samples, level, walk) == {}
    fm, samples, level, walk = row()
    fm['map_type'] = 'MAP_TYPE_UNDERGROUND'
    assert wet_rules.drop_cells(fm, samples, level, walk) == {}


def test_a_cell_with_one_ground_sample_has_no_drop_inside_it_and_is_kept():
    fm, samples, level, walk = row()
    samples[(3, 0)] = [HI]          # one sample: nothing to split
    level[(3, 0)] = HI
    assert wet_rules.drop_cells(fm, samples, level, walk) == {}


def step_map(tmp_path, own):
    """plan() of one walked row whose cell (3, 0) has a drop inside, on ground the game makes; with `own`, that cell alone has ground of Let's Go's. No water anywhere."""
    from test_shore_ground import cells_file
    folder = str(tmp_path)
    n, res = 6, 2
    grid = [[HI if i < 3 * res + 1 else LO for i in range(n * res)] for _ in range(res)]
    files = [cells_file(folder, [(x, 0, HI if x < 3 else LO) for x in range(n) if x != 3], 'made.glb', material='sevii_floor_grass')]
    if own:
        files.append(cells_file(folder, [(3, 0, LO)], 'own.glb'))
    fm = dict(id='t', tiles=['.' * n], cells=[0] * n, behaviors=[0] * n, map_type='MAP_TYPE_ROUTE')
    return wet_rules.plan(fm, files, grid, res)


def test_a_drop_with_no_ground_of_lets_gos_round_it_stops_no_map(tmp_path):
    """Routes 7 and 8 (the first import of 1.3.2): the flat lawn that lay over the cells round it is gone, so nothing beside the cell has a ground to take, and the dry cell was
    called a cell under water and stopped the map."""
    got = step_map(tmp_path, own=False)
    assert got['raised'] == [] and got['dry'] == set()


def test_a_drop_under_a_neighbour_with_no_ground_is_left_as_it_is_never_sunk_to_the_lowest(tmp_path):
    """Cerulean's bridge and Pallet's lawn edge (1.3.2's import): the cell's high neighbour is a deck, no ground, so the halfway level was not taken and the cell fell to the
    LOWEST level beside it: RED walked half a tile inside the deck. It keeps the ground it has; so does one whose own ground alone is Let's Go's."""
    from test_shore_ground import cells_file
    folder = str(tmp_path)
    n, res = 6, 2
    grid = [[HI if i < 3 * res + 1 else LO for i in range(n * res)] for _ in range(res)]
    files = [cells_file(folder, [(x, 0, HI if x < 3 else LO) for x in range(n) if x <= 3], 'deck.glb', material='sevii_floor_grass'),
             cells_file(folder, [(x, 0, LO) for x in range(n) if x > 3], 'low.glb')]
    fm = dict(id='t', tiles=['.' * n], cells=[0] * n, behaviors=[0] * n, map_type='MAP_TYPE_ROUTE')
    assert wet_rules.plan(fm, files, grid, res)['raised'] == []
    assert step_map(tmp_path, own=True)['raised'] == []


def test_a_drop_beside_ground_of_lets_gos_is_spread_to_halfway(tmp_path):
    from test_shore_ground import cells_file
    n, res = 6, 2
    grid = [[HI if i < 3 * res + 1 else LO for i in range(n * res)] for _ in range(res)]
    files = [cells_file(str(tmp_path), [(x, 0, HI if x < 3 else LO) for x in range(n)], 'land.glb')]
    fm = dict(id='t', tiles=['.' * n], cells=[0] * n, behaviors=[0] * n, map_type='MAP_TYPE_ROUTE')
    got = wet_rules.plan(fm, files, grid, res)['raised']
    assert [(c, round(lv, 3)) for c, lv, _ in got] == [((3, 0), round((HI + LO) / 2, 3))]


def test_a_released_map_keeps_its_steps_as_they_shipped(tmp_path):
    """Pallet's west edge: the released importer's files keep their lawn lip, so its walked cells keep the slope up to it (halfway, RED stood a quarter tile under the lip)."""
    from test_shore_ground import cells_file
    n, res = 6, 2
    grid = [[HI if i < 3 * res + 1 else LO for i in range(n * res)] for _ in range(res)]
    files = [cells_file(str(tmp_path), [(x, 0, HI if x < 3 else LO) for x in range(n)], 'land.glb')]
    fm = dict(id='t', tiles=['.' * n], cells=[0] * n, behaviors=[0] * n, map_type='MAP_TYPE_TOWN', steps_kept=True)
    assert wet_rules.plan(fm, files, grid, res)['raised'] == []


def test_the_import_keeps_the_steps_of_the_released_maps_alone():
    import import_letsgo_field as field
    kept = {m for m in field.MAPS if field.wet_map(m, dict(map_type='MAP_TYPE_ROUTE')).get('steps_kept')}
    assert kept == {m for m, v in field.MAPS.items() if v.get('released')} and 'pallet' in kept



def test_one_cell_between_two_that_stand_off_its_level_is_not_raised_alone():
    # Route 4 (8,8): the path's row stands at 9.45 and 9.51, the cell between would stand at 9.70 (BUG-2da18907)
    fm = dict(tiles=['...'] * 3, behaviors=[0] * 9)
    walk = {(x, z) for x in range(3) for z in range(3)}
    at = {(0, 0): 9.95, (1, 0): 9.95, (2, 0): 9.95, (0, 1): 9.45, (2, 1): 9.51, (0, 2): 9.45, (1, 2): 9.45, (2, 2): 9.45}
    samples = {c: [y] * 8 for c, y in at.items()}
    samples[(1, 1)] = [9.95] * 4 + [9.45] * 4
    level = {c: sum(q) / len(q) for c, q in samples.items()}
    assert wet_rules.drop_cells(fm, samples, level, walk) == {}
