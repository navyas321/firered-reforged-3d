"""walked-steps-one-level (Fuchsia's trench in front of the Center): a one- or two-cell strip of walked cells under a plaza, against a map edge or a blocked cell, takes the plaza's
level, its last cells ramp, and nothing else is touched. Made-up towns: no game file. Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_walked_steps.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wet_rules  # noqa: E402

HI, LO = 0.24, -0.25


def town(plaza_to=8, width=1, extra_rows=0):
    """12 wide: rows 0..3 a plaza at HI for x 0..plaza_to and LO beyond it; then `width` strip row(s) at LO; then blocked cells."""
    rows = 4 + width + 1
    tiles = ['.' * 12 for _ in range(rows - 1)] + ['X' * 12]
    level = {}
    for z in range(rows - 1):
        for x in range(12):
            level[(x, z)] = HI if z < 4 and x <= plaza_to else LO
    fm = dict(tiles=tiles, behaviors=[0] * (12 * rows))
    walk = set(level)
    return fm, level, walk


def stepped(fm, level, walk):
    got = wet_rules.strip_cells(fm, level, walk)
    new = dict(level)
    new.update({c: v[0] for c, v in got.items()})
    return got, new


def worst_step(level, walk, pairs_only_among=None):
    out = []
    for (x, z) in walk:
        for n in ((x + 1, z), (x, z + 1)):
            if n in walk:
                out.append((abs(level[(x, z)] - level[n]), (x, z), n))
    return max(out)


def test_a_one_cell_strip_under_a_plaza_takes_the_plaza_level_and_its_ends_ramp():
    fm, level, walk = town(plaza_to=7)
    got, new = stepped(fm, level, walk)
    assert got, 'the strip under the plaza is lifted'
    assert all(z == 4 for _, z in got), sorted(got)                                      # only the strip row, nothing of the plaza or the open ground
    assert all(got[(x, 4)][0] == HI for x in range(0, 4)), [got[(x, 4)][0] for x in range(0, 4)]       # the trench is gone along its length
    # the plaza's own ground beyond the strip is not touched; no new step over the limit between the strip and the ground it runs into
    d, a, b = worst_step(new, {c for c in walk if c[1] == 4})
    assert d <= wet_rules.STRIP_STEP + 1e-9, (d, a, b)
    # along the strip's length every neighbour pair is within the step: the ramp spreads the 0.49 over its cells
    assert (10, 4) not in got and level[(10, 4)] == LO


def test_a_two_cell_strip_is_lifted_and_a_four_cell_one_is_not():
    fm, level, walk = town(plaza_to=11, width=2)
    got, _ = stepped(fm, level, walk)
    assert {z for _, z in got} == {4, 5}, sorted(got)
    fm, level, walk = town(plaza_to=11, width=4)
    assert wet_rules.strip_cells(fm, level, walk) == {}, 'four cells across is the town, not a strip'


def test_a_step_with_a_ledge_or_stairs_or_a_cave_is_left():
    fm, level, walk = town(plaza_to=11)
    fm['behaviors'] = [0x2A if i // 12 == 4 else 0 for i in range(len(fm['behaviors']))]      # the strip row is stairs
    assert wet_rules.strip_cells(fm, level, walk) == {}
    fm, level, walk = town(plaza_to=11)
    fm['map_type'] = 'MAP_TYPE_UNDERGROUND'
    assert wet_rules.strip_cells(fm, level, walk) == {}


def test_a_step_of_less_than_the_limit_is_left_and_open_ground_below_a_plaza_is_not_a_strip():
    fm, level, walk = town(plaza_to=11)
    low = dict(level)
    for c in low:
        if c[1] < 4:
            low[c] = LO + 0.25
    assert wet_rules.strip_cells(fm, low, walk) == {}
    # the same plaza with open walkable ground continuing beyond the strip is a terrace foot, not a trench against an edge
    fm, level, walk = town(plaza_to=11)
    fm['tiles'] = ['.' * 12] * 7
    fm['behaviors'] = [0] * (12 * 7)
    level.update({(x, z): LO for x in range(12) for z in (5,)})
    walk = set(level)
    assert wet_rules.strip_cells(fm, level, walk) == {}
