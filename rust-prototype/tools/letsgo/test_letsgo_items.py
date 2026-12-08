"""0.19.0 (D-578): import_letsgo_items.py's rules, no game files. usage: python tools/letsgo/test_letsgo_items.py"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_items as I  # noqa: E402


class Items(unittest.TestCase):
    def test_names_are_the_games_key(self):
        self.assertEqual(I.norm("Pok\u00e9 Ball"), "pokeball")
        self.assertEqual(I.norm("Poke\u0301 Ball"), "pokeball", "the composed and the decomposed accent key alike")
        self.assertEqual(I.norm("X Sp. Atk"), "xspatk")

    def test_a_texture_is_an_item_by_its_number(self):
        self.assertEqual(I.item_number("item_0017^j"), 17)
        self.assertIsNone(I.item_number("item_dummy^j"))

    def test_the_plan_names_each_texture_by_its_line_of_the_item_names(self):
        names = ["None", "Master Ball", "Ultra Ball", "", "Potion", "Potion"]
        got = I.plan(names, ["item_0001^j", "item_0002^j", "item_0003^j", "item_0004^j", "item_0005^j", "item_0009^j", "item_dummy^j"])
        self.assertEqual(sorted(got), ["masterball", "potion", "ultraball"])
        self.assertEqual(got["potion"][0], 4, "a name two lines share goes to the first number; a number past the names is no item")

    def test_the_real_item_names_read_when_the_romfs_is_here(self):
        romfs = os.environ.get("LETSGO_ROMFS", r"C:/Users/navya/Downloads/workspace/firered-build/lg-work/romfs")
        path = os.path.join(romfs, "bin", "app", "icon_item", "itemdummy.arc")
        if not os.path.exists(path):
            self.skipTest("no Let's Go RomFS here")
        import bntx
        from import_letsgo_masters import messages
        names = messages(os.path.join(romfs, "bin", "message", "English", "common", "itemname.dat"))
        blob = next(v for k, v in I.sarc_files(open(path, "rb").read()).items() if k.endswith(".bntx"))
        got = I.plan(names, [t["name"] for t in bntx.textures(blob)])
        for want in ("potion", "pokeball", "masterball", "antidote"):
            self.assertIn(want, got)
        self.assertEqual(got["potion"][1], "Potion")


    def test_the_16_bit_icon_format_reads_red_low_then_green_then_blue_and_alpha_on_top(self):
        import bntx
        words = [0x801F, 0x83E0, 0xFC00, 0x001F]       # red, green, blue (opaque), then red with the alpha bit off
        lin = b"".join(w.to_bytes(2, "little") for w in words)
        self.assertEqual(list(bntx.rgb5a1(lin, 4, 1)), [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 0, 0, 0])

    def test_a_real_item_icon_of_the_16_bit_format_is_read_the_right_way_round(self):
        romfs = os.environ.get("LETSGO_ROMFS", r"C:/Users/navya/Downloads/workspace/firered-build/lg-work/romfs")
        path = os.path.join(romfs, "bin", "app", "icon_item", "itemdummy.arc")
        if not os.path.exists(path):
            self.skipTest("no Let's Go RomFS here")
        import bntx
        blob = next(v for k, v in I.sarc_files(open(path, "rb").read()).items() if k.endswith(".bntx"))
        tex = {t["name"]: t for t in bntx.textures(blob)}
        self.assertEqual(tex["item_0003^j"]["fmt"], 0x501)
        great = bntx.to_image(tex["item_0003^j"]).convert("RGBA")
        ultra = bntx.to_image(tex["item_0002^j"]).convert("RGBA")
        top = lambda im: max(im.getcolors(1024), key=lambda c: (c[1][3] == 255 and c[1][:3] not in ((0, 0, 0),), c[0] * (max(c[1][:3]) - min(c[1][:3]) > 80)))[1]
        r, g, b, _ = top(great)
        self.assertGreater(b, r + 80, "the Great Ball's top is blue")
        r, g, b, _ = top(ultra)
        self.assertGreater(r, b + 80, "the Ultra Ball's top is yellow")


if __name__ == "__main__":
    unittest.main()
