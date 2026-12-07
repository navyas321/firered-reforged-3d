import unittest
import scene_fit as S


class Fit(unittest.TestCase):
    def test_a_turned_and_slid_floor_is_found(self):
        walk = {(x, z) for x in range(0, 12) for z in range(0, 5)} | {(x, z) for x in range(2, 5) for z in range(5, 9)}
        for turn in S.TURNS:
            # A floor that is `walk` turned back by `turn` and slid, with a margin of ground round it.
            base = {(x - 40, z + 17) for x, z in walk} | {(x - 40, z + 17) for x in range(-2, 14) for z in range(-1, 6)}
            floor = S.turned(base, (360 - turn) % 360)
            t, at, covered, total = S.fit(floor, walk)
            self.assertEqual((covered, total), (len(walk), len(walk)), turn)
            self.assertTrue(all((x - at[0], z - at[1]) in S.turned(floor, t) for x, z in walk))


if __name__ == "__main__":
    unittest.main()
