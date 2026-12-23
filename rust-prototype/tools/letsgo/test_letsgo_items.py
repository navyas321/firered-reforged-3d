"""0.19.0 (D-578, D-592): import_letsgo_items.py's rules. usage: python tools/letsgo/test_letsgo_items.py"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_items as I  # noqa: E402

ROMFS = os.environ.get("LETSGO_ROMFS", r"C:/Users/navya/Downloads/workspace/firered-build/lg-work/romfs")


def real_textures():
    """The real icon textures by name and the real item names, or None when no Let's Go RomFS is here."""
    path = os.path.join(ROMFS, "bin", "app", "icon_item", "itemdummy.arc")
    if not os.path.exists(path):
        return None
    import bntx
    from import_letsgo_masters import messages
    names = messages(os.path.join(ROMFS, "bin", "message", "English", "common", "itemname.dat"))
    blob = next(v for k, v in I.sarc_files(open(path, "rb").read()).items() if k.endswith(".bntx"))
    return {t["name"]: t for t in bntx.textures(blob)}, names


class Items(unittest.TestCase):
    def test_a_texture_is_an_item_by_its_number(self):
        self.assertEqual(I.item_number("item_0017^j"), 17)
        self.assertIsNone(I.item_number("item_dummy^j"))

    def test_the_plan_keys_each_twin_by_its_constant(self):
        names = ["None", "Master Ball", "Ultra Ball", "", "Potion", "X Sp. Atk"]
        rows = [dict(firered="ITEM_MASTER_BALL", letsgo=1, letsgo_name="Master Ball", file="master_ball"),
                dict(firered="ITEM_X_SPECIAL", letsgo=5, letsgo_name="X Sp. Atk", file="x_special"),
                dict(firered="ITEM_POTION", letsgo=4, letsgo_name="Potion", file="potion")]
        got = I.plan(names, ["item_0001^j", "item_0002^j", "item_0005^j", "item_dummy^j"], rows)
        self.assertEqual(sorted(got), ["master_ball", "x_special"], "a twin Let's Go draws no picture of (POTION here) is left out")
        self.assertEqual(got["x_special"][1], "item_0005^j")

    def test_a_twin_whose_number_names_another_item_stops_the_run(self):
        rows = [dict(firered="ITEM_POTION", letsgo=1, letsgo_name="Potion", file="potion")]
        with self.assertRaises(SystemExit):
            I.plan(["None", "Master Ball"], ["item_0001^j"], rows)

    def test_the_16_bit_icon_format_reads_red_low_then_green_then_blue_and_alpha_on_top(self):
        import bntx
        words = [0x801F, 0x83E0, 0xFC00, 0x001F]       # red, green, blue (opaque), then red with the alpha bit off
        lin = b"".join(w.to_bytes(2, "little") for w in words)
        self.assertEqual(list(bntx.rgb5a1(lin, 4, 1)), [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 0, 0, 0])

    def test_the_real_table_gives_the_renamed_items_their_lets_go_pictures(self):
        real = real_textures()
        if real is None:
            self.skipTest("no Let's Go RomFS here")
        tex, names = real
        got = I.plan(names, list(tex), I.twins())
        self.assertEqual(len(got), 92, "92 of the game's items have a Let's Go picture")
        want = {"paralyze_heal": 22, "x_special": 61, "x_defend": 58, "elixir": 40, "max_elixir": 41, "lift_key": 700,
                "oaks_parcel": 459, "poke_ball": 4, "potion": 17, "pidgeotite": 762}
        self.assertEqual({k: got[k][0]["letsgo"] for k in want}, want)
        self.assertEqual({k: got[k][1] for k in ("paralyze_heal", "x_special")}, {"paralyze_heal": "item_0022^j", "x_special": "item_0061^j"})

    def test_the_balls_are_drawn_in_the_view_of_lets_gos_shake_camera_at_its_icons_size(self):
        real = real_textures()
        if real is None:
            self.skipTest("no Let's Go RomFS here")
        view = I.ball_view(ROMFS, real[0])
        # a turn of 5.0 degrees down about x (2 asin 0.043625), Let's Go's 27.2 degree lens, 18 of the icons' 32 pixels
        self.assertEqual(view["rotation"], [-0.043625, 0.0, 0.0, 0.999048])
        self.assertEqual(view["fov"], 0.475326)
        self.assertEqual(view["fill"], 18 / 32)
        self.assertEqual(view["balls"], {"poke_ball": "ball_poke", "master_ball": "ball_master", "ultra_ball": "ball_ultra",
                                         "great_ball": "ball_great", "premier_ball": "ball_premier"})

    def test_a_real_item_icon_of_the_16_bit_format_is_read_the_right_way_round(self):
        real = real_textures()
        if real is None:
            self.skipTest("no Let's Go RomFS here")
        import bntx
        tex, _ = real
        self.assertEqual(tex["item_0003^j"]["fmt"], 0x501)
        great = bntx.to_image(tex["item_0003^j"]).convert("RGBA")
        ultra = bntx.to_image(tex["item_0002^j"]).convert("RGBA")
        self.assertEqual(great.getpixel((16, 8)), (57, 148, 255, 255), "the Great Ball's top is blue")
        self.assertEqual(ultra.getpixel((16, 8)), (255, 213, 57, 255), "the Ultra Ball's H is yellow")
        self.assertEqual(great.getpixel((8, 8)), (32, 32, 32, 0), "the corner is clear")


if __name__ == "__main__":
    unittest.main()


class SixteenBitPictures(unittest.TestCase):
    def test_a_five_six_five_picture_is_read_red_low(self):
        # type 0x07 (two moves' pictures): red in the low five bits, as the 0x05 type keeps it
        import bntx
        data = bytes((0x1F, 0x00)) + bytes(510)
        im = bntx.to_image(dict(name='made', fmt=0x0701, w=1, h=1, block_h=1, data=data))
        self.assertEqual(im.convert('RGBA').getpixel((0, 0)), (255, 0, 0, 255))
        green = bytes((0xE0, 0x07)) + bytes(510)
        self.assertEqual(bntx.to_image(dict(name='made', fmt=0x0701, w=1, h=1, block_h=1, data=green)).convert('RGBA').getpixel((0, 0)), (0, 255, 0, 255))
