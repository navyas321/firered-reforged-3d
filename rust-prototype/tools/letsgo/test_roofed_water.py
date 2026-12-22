"""BUG-1aadb31e: the cells under a roof that stands out over water are water to look at and get no deck. Made-up map; no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import harbour_rules  # noqa: E402


def fm():
    tiles = ['..WWWWW', '..W...W', '..XXXXX']      # (3..5,1) under a roof: water round them and the house below
    high = [3 if t != 'W' else 1 for row in tiles for t in row]
    for x in (3, 4, 5):
        high[7 + x] = 1
    return dict(tiles=tiles, cells=[e << 12 for e in high], behaviors=[0] * 21)


def test_only_the_cells_no_land_reaches_are_under_the_roof():
    assert area_rules.roofed_water(fm()) == {(3, 1), (4, 1), (5, 1)}
    joined = fm()
    joined['tiles'][1] = '......W'
    joined['cells'][7 + 2] = 3 << 12
    assert area_rules.roofed_water(joined) == set(), 'land reaches them: a walk'


def test_no_deck_is_laid_under_the_roof():
    grid = [[0.0] * 14 for _ in range(6)]
    quads, grass, _ = harbour_rules.plan_walk(fm(), [], grid, [], 2)
    laid = {c for c, _ in quads} | set(grass)
    assert (0, 0) in laid and not laid & {(3, 1), (4, 1), (5, 1)}, laid
