"""BUG-7dd05917: a room's floor is never the lawn Let's Go lays round its house (import_letsgo_rooms.ground_texture counts a ground face
only inside the room's bounds, room_box). The first test needs no game files; the second reads the three room models with a ground face
at the floor from your own Let's Go files (FIRERED_LETSGO_ROMFS), else it is skipped.
usage: python tools/letsgo/test_room_floor_inside.py"""
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)


def flat(mi, x0, x1, z0, z1, y):
    """Two upward triangles over a rectangle at height y, as Model.triangles yields them."""
    v = [(x0, y, z0), (x0, y, z1), (x1, y, z1), (x1, y, z0)]
    uv = [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)]
    for f in ((0, 1, 2), (0, 2, 3)):
        yield mi, f, {0: v, 3: uv}, None


class House:
    """A house's room model: the lawn past its door (outside the room, more area than anything inside) and, if asked, a ground of
    the room's own (the Pewter Gym's arena field)."""
    m = {"bones": [{"parent": -1}], "materials": [{"shader": "FieldGroundShader", "name": "lawn"}, {"shader": "FieldGroundShader", "name": "rug"}]}

    def __init__(self, rug):
        self.rug = rug

    def triangles(self, roots):
        yield from flat(0, -3000.0, -1000.0, -3000.0, 3000.0, 0.0)
        if self.rug:
            yield from flat(1, 100.0, 300.0, 100.0, 300.0, 0.0)


class GroundInsideTheRoom(unittest.TestCase):
    def test_the_lawn_round_a_house_is_never_its_floor_but_a_ground_inside_is(self):
        import import_letsgo_rooms as R
        tex = tempfile.mkdtemp()
        for n in ("lawn", "rug"):
            open(os.path.join(tex, n + ".png"), "wb").close()
        saved = R.room_box, R.gf2glb.choose, R.gf2glb.tex_name
        R.room_box = lambda model: ((0.0, 800.0), (0.0, 800.0))
        R.gf2glb.choose = lambda shader, mat, m, a, b: (shader, None)
        R.gf2glb.tex_name = lambda m, mat, shader: mat["name"]
        try:
            self.assertEqual(R.ground_texture(House(False), tex), (None, None), "the lawn outside the room is never its floor")
            self.assertEqual(R.ground_texture(House(True), tex)[0], "rug", "a ground inside the room still is, though the lawn has more area")
        finally:
            R.room_box, R.gf2glb.choose, R.gf2glb.tex_name = saved

    def test_the_condominiums_and_fuchsias_house_take_their_floor_part_and_the_pewter_gym_its_field(self):
        """Over Let's Go's own models: the census of the 252 rooms found a ground face at the floor in three rooms' own models. The
        Celadon Condominiums 1F's and Fuchsia House 2's lie all outside the room (the lawn seen through the door: no ground, so the
        floor part's picture is the floor); the Pewter Gym's arena field lies all inside (its ground is the floor, BL-3235)."""
        romfs = os.environ.get("FIRERED_LETSGO_ROMFS", "")
        if not os.path.isdir(os.path.join(romfs, "bin", "field", "model", "t003gym")):
            self.skipTest("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        import gf2glb
        import import_letsgo_rooms as R
        for key, want in (("t007r01/t007r0101_00", None), ("t008r03/t008r0301_00", None), ("t003gym/t003gym01_00", "grd001_t003gym")):
            own = R.Model(romfs, key)
            tex = tempfile.mkdtemp()
            for mat in own.m["materials"]:
                sh, _ = gf2glb.choose(mat["shader"] or "", mat, own.m, 1.0, 0.0)
                t = gf2glb.tex_name(own.m, mat, sh) if sh else None
                if t:
                    open(os.path.join(tex, t + ".png"), "wb").close()
            bone = own.surface("floor")
            self.assertIsNotNone(bone, key)
            ftop = own.extent([bone])[1][1]
            self.assertEqual(R.ground_texture(own, tex, ftop - 1.0)[0], want, key)


if __name__ == "__main__":
    unittest.main()
