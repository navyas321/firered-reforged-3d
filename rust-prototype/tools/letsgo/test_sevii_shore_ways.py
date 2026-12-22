"""M2 / C2 (the Sevii map): every way out of `wet_rules.apply` lays the bank (and the bed the short way lays) on a made island, on made scenes, no game files.
The three ways: no neighbour (the short way); a neighbour with water past the edge whose drawn ground lies under the sea, so nothing is cut ("nothing
drawn above the level": the exit that skipped the shore steps); a neighbour with a piece of ground cut (the long way)."""
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import wet_rules  # noqa: E402
from test_wet_rules import fm_of, ground_scene, water_scene  # noqa: E402


def cliff(folder):
    """A steep face in the island's own cliff material, well inside the land: it gives the bank its material (as in test_wet_rules' bank test)."""
    g = gf2glb.GLB()
    mi = g.material('sevii_cliff_1', None, False, True, color=(0.5, 0.4, 0.3, 1.0), extras=None)
    pos = [(-0.3, -1.0, -0.5), (-0.3, -1.0, 0.5), (-0.3, 0.0, 0.5), (-0.3, 0.0, -0.5)]
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(1.0, 0.0, 0.0)] * 4, 'VEC3'), TEXCOORD_0=g.acc([(0.0, 0.0)] * 4, 'VEC2')),
                indices=g.acc([0, 1, 2, 0, 2, 3], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='wall', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    path = os.path.join(folder, 'wall.glb')
    g.save(path)
    return path


def island(past_y=None):
    """Run `apply` on a made island ['.WW'] with the sea at -0.5; `past_y`: None = no neighbour, else a neighbour of water on the right and a quad of
    ground on its cell 3 at that height. Returns (log lines, the names of the scenes the entry holds afterwards)."""
    folder = tempfile.mkdtemp()
    tiles = ['.WW']
    parts = [ground_scene(folder, [0], [[0.0] * 8]), cliff(folder), water_scene(folder, [1, 2], -0.5)]
    fm, maps = fm_of(tiles), None
    if past_y is not None:
        parts.append(water_scene(folder, [3], past_y, material='grass01_com', extras=None, name='past.glb'))
        fm = dict(fm, connections=[dict(direction='right', offset=0, map='n')])
        maps = dict(t=fm, n=dict(id='n', tiles=['WW'], connections=[]))
    json.dump(dict(res=1, width=3, height=1, grid=[[0.0] * 3], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
    json.dump({'t': dict(sevii=True, scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in parts])}, open(os.path.join(folder, 'scenery.json'), 'w'))
    lines = []
    wet_rules.apply(folder, 't', fm, log=lines.append, maps=maps)
    names = [os.path.basename(e['path']) for e in json.load(open(os.path.join(folder, 'scenery.json')))['t']['scenes']]
    return lines, names


class ShoreWays(unittest.TestCase):
    def test_the_short_way_lays_the_bank(self):
        lines, names = island()
        self.assertIn('t_bank.glb', names, lines)

    def test_both_short_ways_keep_the_plain_short_ways_order_bank_then_bed_then_fade(self):
        # The plain short way's order is kept exactly (its made output must not change); the early exit joins it, with the same order.
        for past_y in (None, -2.0):
            calls = []
            saved = {k: getattr(wet_rules, k) for k in ('bank_step', 'bed_step', 'fade_step')}
            try:
                for k, short in (('bank_step', 'bank'), ('bed_step', 'bed'), ('fade_step', 'fade')):
                    def spy(*a, _k=k, _n=short, **kw):
                        calls.append(_n)
                        return saved[_k](*a, **kw)
                    setattr(wet_rules, k, spy)
                island(past_y=past_y)
            finally:
                for k, v in saved.items():
                    setattr(wet_rules, k, v)
            self.assertEqual(calls[:3], ['bank', 'bed', 'fade'], "past_y=%s: %s" % (past_y, calls))

    def test_the_exit_that_cuts_nothing_lays_the_bank_and_the_bed_the_short_way_lays(self):
        short_lines, short = island()
        lines, names = island(past_y=-2.0)
        self.assertTrue(any('nothing drawn above the level' in line for line in lines), "the made map takes the exit this test is about: %s" % lines)
        self.assertIn('t_bank.glb', names, "Water Labyrinth: no bank on this way out")
        self.assertEqual('t_bed.glb' in names, 't_bed.glb' in short, "and the bed the short way lays")

    def test_the_long_way_lays_the_bank_and_the_bed_the_short_way_lays(self):
        short_lines, short = island()
        lines, names = island(past_y=0.5)
        self.assertFalse(any('nothing drawn above the level' in line for line in lines), "the made map takes the long way: %s" % lines)
        self.assertIn('t_bank.glb', names, "the long way's bank: if this fails alone the order of the fade and the cuts is not the whole of C2")
        self.assertEqual('t_bed.glb' in names, 't_bed.glb' in short)


if __name__ == '__main__':
    unittest.main()
