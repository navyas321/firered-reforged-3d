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


def _tree():
    from PIL import Image
    root = tempfile.mkdtemp()
    for t, pals in (("primary/general", range(7)), ("secondary/x", range(7, 13))):
        d = os.path.join(root, "data", "tilesets", t)
        os.makedirs(os.path.join(d, "palettes"))
        for p in pals:
            open(os.path.join(d, "palettes", "%02d.pal" % p), "w", encoding="ascii").write("JASC-PAL\n0100\n16\n" + "0 0 0\n" + "200 100 50\n" * 15)
        img = Image.new("P", (16, 8), 1)
        img.putpalette([0] * 768)
        img.save(os.path.join(d, "tiles.png"))
        open(os.path.join(d, "metatiles.bin"), "wb").write(struct.pack("<8H", *([0] * 4 + [0x1000 | 1] * 4)) * 4)
    return root


class MadePiecesTakeFireRedsColours(unittest.TestCase):
    """furn-made-by-rule: a piece made by rule is the colour of FireRed's own tile on its cells, not a fixed one."""

    def test_the_tint_of_a_piece_s_cells_is_the_mean_of_their_metatiles_as_0_to_1_and_none_without_the_tree(self):
        fr = {"tilesets": ["primary/general", "secondary/x"], "cells": [0, 1, 2], "tiles": ["..."]}
        got = T.cell_tint(_tree(), fr, [(0, 0), (1, 0)])
        self.assertEqual([round(v, 3) for v in got], [0.784, 0.392, 0.196])
        self.assertIsNone(T.cell_tint(os.path.join(tempfile.mkdtemp(), "none"), fr, [(0, 0)]), "no FireRed tree: the maker's own colours")
        self.assertIsNone(T.cell_tint(_tree(), fr, []))

    def test_a_maker_given_a_tint_draws_its_main_material_in_it_and_keeps_its_accents(self):
        import json
        import import_letsgo_rooms as R

        def colours(fn, tint):
            out = os.path.join(tempfile.mkdtemp(), "m.glb")
            fn(out, 1.0, 1.0, tint=tint) if tint else fn(out, 1.0, 1.0)
            raw = open(out, "rb").read()
            n = struct.unpack("<I", raw[12:16])[0]
            return {m["name"]: m["pbrMetallicRoughness"]["baseColorFactor"][:3] for m in json.loads(raw[20:20 + n])["materials"]}
        tint = (0.2, 0.4, 0.6)
        for fn, main, accent in ((R.machine_piece, "body", "strip"), (R.statue_piece, "plinth", "figure"), (R.crate_piece, "plank", "batten"),
                                 (R.barrel_piece, "wood", "hoop"), (R.flight_piece, "step", None), (R.door_piece, "leaf", "brass")):
            plain, tinted = colours(fn, None), colours(fn, tint)
            self.assertEqual([round(v, 2) for v in tinted[main]], list(tint), fn.__name__)
            self.assertNotEqual(plain[main], tinted[main], fn.__name__)
            if accent:
                self.assertEqual(plain[accent], tinted[accent], fn.__name__ + ": the accents keep their own")

    def test_the_importer_asks_only_the_makers_that_take_a_tint_and_only_where_the_tree_is(self):
        import import_letsgo_rooms as R
        proto = tempfile.mkdtemp()
        fr = {"tilesets": ["primary/general", "secondary/x"], "cells": [0], "tiles": ["."]}
        self.assertEqual(R.tint_of("machine", proto, fr, [(0, 0)]), {}, "no FireRed tree under the prototype: the maker's own colours")
        import shutil
        shutil.copytree(_tree(), os.path.join(proto, "reference", "pokefirered"))
        self.assertEqual(sorted(R.tint_of("machine", proto, fr, [(0, 0)])), ["tint"])
        self.assertEqual(R.tint_of("firstaid", proto, fr, [(0, 0)]), {}, "a maker with no tinted material is not asked")
        self.assertEqual(R.tint_of("statue", proto, None, [(0, 0)]), {})


if __name__ == "__main__":
    unittest.main()
