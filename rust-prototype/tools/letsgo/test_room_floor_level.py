"""BUG-0ebaef92: a room with no floor part takes its floor picture from the level faces at Let's Go's floor level (y = 0,
import_letsgo_rooms.FLOOR_Y), never from the height most of the upward area lies at: a roof's model holds the city below it, and its
lawn was the roofs' floor. The first test needs no game files; the second reads the three models whose floor comes from their level faces
(the two roofs' and the Saffron Gym's) from your own Let's Go files (FIRERED_LETSGO_ROMFS), else it is skipped.
usage: python tools/letsgo/test_room_floor_level.py"""
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)


def flat(mi, x0, x1, z0, z1, y):
    v = [(x0, y, z0), (x0, y, z1), (x1, y, z1), (x1, y, z0)]
    uv = [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)]
    for f in ((0, 1, 2), (0, 2, 3)):
        yield mi, f, {0: v, 3: uv}, None


class Roof:
    """A roof's model: no floor or wall part by name, the city below (most of the upward area) and the roof's own deck at y = 0."""
    m = {"bones": [{"parent": -1}], "materials": [{"shader": "x", "name": "lawn"}, {"shader": "x", "name": "deck"}]}
    box = None

    def surface(self, word):
        return None

    def triangles(self, roots):
        yield from flat(0, -6500.0, 6500.0, -17000.0, -8000.0, -3100.0)
        yield from flat(1, 100.0, 2500.0, -9500.0, -7800.0, 0.0)


class FloorLevel(unittest.TestCase):
    def test_a_roofs_floor_is_its_deck_at_lets_go_s_floor_level_not_the_city_below(self):
        import import_letsgo_rooms as R
        tex = tempfile.mkdtemp()
        for n in ("lawn", "deck"):
            open(os.path.join(tex, n + ".png"), "wb").close()
        saved = R.gf2glb.choose, R.gf2glb.tex_name
        R.gf2glb.choose = lambda shader, mat, m, a, b: (shader, None)
        R.gf2glb.tex_name = lambda m, mat, shader: mat["name"]
        try:
            self.assertEqual(R.floor_texture(Roof(), tex)[0], "deck", "the roof's floor is its deck at y = 0")
            self.assertEqual({Roof.m["materials"][mi]["name"] for mi, _, _, _ in R.level_faces(Roof(), R.FLOOR_Y)}, {"deck"})
            # room_box keeps its rule (the height most of the upward area lies at): only the floor's picture changes.
            self.assertEqual({Roof.m["materials"][mi]["name"] for mi, _, _, _ in R.level_faces(Roof())}, {"lawn"})
        finally:
            R.gf2glb.choose, R.gf2glb.tex_name = saved

    def test_the_roofs_and_the_saffron_gym_take_the_picture_at_their_floor_level(self):
        romfs = os.environ.get("FIRERED_LETSGO_ROMFS", "")
        if not os.path.isdir(os.path.join(romfs, "bin", "field", "model", "t007r01")):
            self.skipTest("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        import gf2glb
        import import_letsgo_rooms as R
        for key, want in (("t007r01/t007r0104_00", "rooftop03_t007r01"), ("t007r05/t007r0506_00", "rooftop04_t007r05"), ("t011gym/t011gym01_00", "building03_t011gym")):
            own = R.Model(romfs, key)
            self.assertIsNone(own.surface("floor"), key)
            tex = tempfile.mkdtemp()
            for mat in own.m["materials"]:
                sh, _ = gf2glb.choose(mat["shader"] or "", mat, own.m, 1.0, 0.0)
                t = gf2glb.tex_name(own.m, mat, sh) if sh else None
                if t:
                    open(os.path.join(tex, t + ".png"), "wb").close()
            self.assertEqual(R.floor_texture(own, tex)[0], want, key)


if __name__ == "__main__":
    unittest.main()
