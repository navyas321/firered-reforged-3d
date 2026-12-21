"""border-step-r22: what settle_borders levels stays level through the passes that follow it (hand-made maps, pure Python).
Viridian to Route 22 shipped 0.256 at one pair (the limit 0.25) with no "border step left" line: settle_borders had left the pair within the limit, then
straighten_risers (GRID-EDGES-1221 part 2) rewrote the samples of the border cell but its centre, the mean of the four samples, moved by a sixteenth of the
slope of its line, and nothing looked at the border again."""
import copy
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import terrain, import_letsgo_field as imp, world_fit  # noqa: E402
from test_seam_settle import RES, QUIET, rows_map, flat  # noqa: E402

W, H = 8, 10


def maps_and_made(theirs):
    a = rows_map('a', ['.' * W] * H, [dict(direction='left', map='b', offset=0)])
    b = rows_map('b', ['.' * W] * H, [dict(direction='right', map='a', offset=0)])
    return {'a': a, 'b': b}, {'b': flat(W, H, theirs)}


def worst(maps, made, grid):
    a, b = maps['a'], maps['b']
    return max(abs(terrain.sample(RES, grid, *ca) - terrain.sample(RES, made['b']['grid'], *cb))
               for ca, cb, both in world_fit.shared_edge(a, b, a['connections'][0]) if both)


def hill(seed, theirs):
    """A's own ground: a slope rising away from the border and a ripple, so its border cells are moved and hold a bank."""
    rnd = random.Random(seed)
    k, p, q = rnd.uniform(0.1, 0.45), rnd.uniform(0, 6), rnd.uniform(0.2, 0.7)
    return [[round(theirs + 0.3 + k * (i / RES) + q * math.sin(j / 3.0 + p), 3) for i in range(W * RES)] for j in range(H * RES)]


def passes_after_settle(a, grid, level, maps, made):
    imp.level_walkable(a, grid, RES, log=QUIET)
    imp.straighten_risers(a, grid, level, RES, log=QUIET, made=made)
    imp.stairs_slope(a, grid, RES, QUIET)


def test_the_border_settle_borders_levelled_is_level_after_the_passes_that_follow():
    for seed in range(12):
        maps, made = maps_and_made(4.0)
        a = maps['a']
        grid = hill(seed, 4.0)
        level = copy.deepcopy(grid)
        imp.settle_borders(a, grid, RES, maps, made, log=QUIET)
        imp.level_walkable(a, grid, RES, log=QUIET)
        settled = worst(maps, made, grid)
        passes_after_settle(a, grid, level, maps, made)
        assert worst(maps, made, grid) <= settled + 0.001, (seed, settled, worst(maps, made, grid))
