"""furn-made-by-rule: the tile-colour helper reads a FireRed metatile's mean colour."""
import os
import struct
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import tile_colour as T


class MetatileColour(unittest.TestCase):
    def test_the_mean_of_the_opaque_pixels_with_the_upper_layer_over_the_lower(self):
        flat = lambda v: [v] * 64
        pal = lambda p: [(0, 0, 0), (200, 0, 0), (0, 0, 100)]
        # lower layer: four tiles of index 1 (red); upper layer: tile 1 (blue) over the first quarter, three clear tiles
        entries = [0, 0, 0, 0, 1, 2, 2, 2]
        tiles = lambda n: flat({0: 1, 1: 2, 2: 0}[n])
        got = T.metatile_colour(entries, tiles, pal)
        self.assertEqual(got, (150, 0, 25))   # a quarter blue over three quarters red

    def test_a_flipped_tile_reads_its_pixels_mirrored_and_a_clear_metatile_has_no_colour(self):
        pal = lambda p: [(0, 0, 0), (100, 100, 100)]
        left = [1 if x < 4 else 0 for y in range(8) for x in range(8)]
        right = [0 if x < 4 else 1 for y in range(8) for x in range(8)]
        tiles = lambda n: left if n == 0 else right
        self.assertEqual(T.metatile_colour([0x0400] + [0] * 3 + [2] * 4, tiles, pal), (100, 100, 100))
        self.assertIsNone(T.metatile_colour([2] * 8, lambda n: [0] * 64, pal))

    def test_a_metatile_is_read_from_the_decomp_tree(self):
        from PIL import Image
        root = tempfile.mkdtemp()
        for t, pals in (("primary/general", range(7)), ("secondary/x", range(7, 13))):
            d = os.path.join(root, "data", "tilesets", t)
            os.makedirs(os.path.join(d, "palettes"))
            for p in pals:
                open(os.path.join(d, "palettes", "%02d.pal" % p), "w", encoding="ascii").write("JASC-PAL\n0100\n16\n" + "0 0 0\n" + "10 20 30\n" * 15)
            img = Image.new("P", (16, 8), 1)
            img.putpalette([0] * 768)
            img.save(os.path.join(d, "tiles.png"))
            open(os.path.join(d, "metatiles.bin"), "wb").write(struct.pack("<8H", *([0] * 4 + [0x1000 | 1] * 4)) * 1)
        self.assertEqual(T.tile_colour(root, ["primary/general", "secondary/x"], 0), (10, 20, 30))


if __name__ == "__main__":
    unittest.main()
