"""BUG-1ca8260a (the #1240 review): a fence anchor whose upper layer is a roof's edge strip must not pull in every metatile with that strip.
Runs the part of import_world.py that works out the kinds (up to decode_layout; the rest imports the whole world) against the pinned decomp."""
import os
import pathlib
import unittest

HERE = pathlib.Path(__file__).resolve().parent
REF = HERE.parent / 'reference' / 'pokefirered'


def load():
    src = (HERE / 'import_world.py').read_text(encoding='utf-8')
    ns = {'__file__': str(HERE / 'import_world.py'), '__name__': 'import_world_kinds'}
    exec(compile(src[:src.index('def decode_layout')], 'import_world.py', 'exec'), ns)
    return ns


@unittest.skipUnless(REF.exists(), 'needs the pinned decomp (reference/pokefirered)')
class RoofEdgesAreNoFences(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.k = staticmethod(load()['kind_metatiles'])

    def test_fuchsia_roof_edges_are_stone_and_the_log_fences_stay(self):
        fence = set(self.k('fence', 'primary/general', 'secondary/fuchsia_city'))
        stone = set(self.k('stone', 'primary/general', 'secondary/fuchsia_city'))
        # the roof edge strip over a cliff, a tree crown, grass or sand (Safari Zone West (18..22,15) is 748, 743, 751)
        for m in (692, 693, 694, 736, 737, 738, 743, 748, 751, 752, 754, 808, 810, 811, 812):
            self.assertNotIn(m, fence, m)
            self.assertIn(m, stone, m)
        # the anchors themselves (the strip over its own lower layer) and the leaf-strip posts stay fences, and are never stone
        for m in (730, 734, 818, 768, 769, 770, 784, 785, 786, 776, 777, 778):
            self.assertIn(m, fence, m)
            self.assertNotIn(m, stone, m)

    def test_cerulean_roof_edge_is_stone_and_the_bollards_stay(self):
        fence = set(self.k('fence', 'primary/general', 'secondary/cerulean_city'))
        stone = set(self.k('stone', 'primary/general', 'secondary/cerulean_city'))
        for m in (672, 674, 678, 691, 693):   # (43,7) is 678: the roof's corner
            self.assertNotIn(m, fence, m)
            self.assertIn(m, stone, m)
        for m in (683, 685):
            self.assertIn(m, fence, m)
            self.assertNotIn(m, stone, m)

    def test_no_metatile_is_both_fence_and_stone_on_any_tileset_pair(self):
        ns = load()
        pairs = [('primary/general', s) for s in ('secondary/fuchsia_city', 'secondary/cerulean_city', 'secondary/celadon_city', 'secondary/lavender_town',
                                                    'secondary/vermilion_city', 'secondary/saffron_city', 'secondary/viridian_city', 'secondary/pewter_city')]
        for p, s in pairs:
            both = set(ns['kind_metatiles']('fence', p, s)) & set(ns['kind_metatiles']('stone', p, s))
            self.assertFalse(both, (s, sorted(both)))


if __name__ == '__main__':
    unittest.main()
