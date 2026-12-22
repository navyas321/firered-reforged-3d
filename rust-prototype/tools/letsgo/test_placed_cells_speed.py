"""setup-speed (the buildings step): the faster measures give what the plain ones give, on a made-up map."""
import os
import random
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import terrain  # noqa: E402

RES = 4


def made_map():
    """A 24 x 24 map, a third of it walls."""
    rnd = random.Random(7)
    return {'tiles': [''.join('X' if rnd.random() < 0.33 else '.' for _ in range(24)) for _ in range(24)]}


def made_grid():
    rnd = random.Random(11)
    return [[rnd.random() * 0.8 for _ in range(24 * RES)] for _ in range(24 * RES)]


def made_parts(seed, n=1600):
    """A building of small triangles about its door at (0, 0): some of kind 'walk'."""
    rnd = random.Random(seed)
    parts = []
    for p in range(4):
        tris = []
        for _ in range(n // 4):
            x, z, y = rnd.uniform(-4, 4), rnd.uniform(-6, 0), rnd.choice((0.0, 0.05, 0.6, 1.2, 2.5))
            tris.append(('walk_sheet' if rnd.random() < 0.05 else 'wall_a', tuple((x + rnd.uniform(-.5, .5), y + rnd.uniform(0, .4), z + rnd.uniform(-.5, .5)) for _ in range(3))))
        parts.append(dict(key=p, tris=tris))
    return parts


class Plain:
    """The same ground with no `many`: every measure takes the plain code."""

    def __init__(self, ground):
        self.ground = ground

    def __call__(self, x, z):
        return self.ground(x, z)


class PlacedCellsSpeed(unittest.TestCase):
    def setUp(self):
        self.fm = made_map()
        self.ground = terrain.FrozenGridGround(RES, made_grid())
        self.plain = Plain(self.ground)

    def test_the_lift_is_the_plain_measure_s_float(self):
        for seed in range(6):
            parts = made_parts(seed, 400)
            low = min(v[1] for p in parts for _, t in p['tris'] for v in t)
            for k in (1.0, 0.85):
                for walk in (None, area_rules.walked(self.fm)):
                    dst = (8.0 + seed, 14.0)
                    self.assertEqual(area_rules.sill_dy(parts, (0, 0), dst, k, self.ground, low, walk),
                                     area_rules.sill_dy(parts, (0, 0), dst, k, self.plain, low, walk), (seed, k, walk is None))

    def test_stopping_at_the_first_covered_cell_says_none_only_when_there_is_none(self):
        old, area_rules.STOP_EVERY = area_rules.STOP_EVERY, 16
        try:
            seen = {True: 0, False: 0}
            for seed in range(8):
                parts = made_parts(seed, 40 if seed % 2 else 800)
                for dst in ((12.0, 14.0), (60.0, 60.0)):
                    for kw in ({}, dict(tall=True, apron={(12, 14), (12, 15)}, closed={(12, 14)}), dict(walked_only=False)):
                        full, dy = area_rules.placed_cells(parts, (0, 0), dst, 1.0, self.ground, self.fm, [(12, 14)], **kw)
                        with area_rules.first_only():
                            first, dy_first = area_rules.placed_cells(parts, (0, 0), dst, 1.0, self.ground, self.fm, [(12, 14)], **kw)
                        self.assertEqual(dy, dy_first)
                        self.assertEqual(bool(full), bool(first), (seed, dst, kw))
                        self.assertLessEqual(set(first), set(full), (seed, dst, kw))
                        seen[bool(full)] += 1
            self.assertTrue(seen[True] and seen[False], f'the made map has both covering and clear placements: {seen}')
        finally:
            area_rules.STOP_EVERY = old






class StopAtEnough(unittest.TestCase):
    def test_a_stop_at_n_covered_cells_says_fewer_than_n_only_with_the_whole_count(self):
        old, area_rules.STOP_EVERY = area_rules.STOP_EVERY, 16
        try:
            fm, ground = made_map(), terrain.FrozenGridGround(RES, made_grid())
            stopped = whole = 0
            for seed in range(8):
                parts = made_parts(seed, 40 if seed % 2 else 800)
                for kw in ({}, dict(tall=True, closed={(12, 14)})):
                    full, _ = area_rules.placed_cells(parts, (0, 0), (12.0, 14.0), 1.0, ground, fm, [(12, 14)], **kw)
                    for n in (2, 5, 30):
                        with area_rules.first_only(n):
                            some, _ = area_rules.placed_cells(parts, (0, 0), (12.0, 14.0), 1.0, ground, fm, [(12, 14)], **kw)
                        self.assertLessEqual(set(some), set(full), (seed, n))
                        if len(some) < n:
                            self.assertEqual(some, full, (seed, n, kw))
                            whole += 1
                        else:
                            stopped += 1
            self.assertTrue(stopped and whole, (stopped, whole))
        finally:
            area_rules.STOP_EVERY = old
