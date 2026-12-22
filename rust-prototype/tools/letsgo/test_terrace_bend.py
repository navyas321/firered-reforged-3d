"""card rock-tunnel-torn-walls (BUG-3637cf75): in a terraced cave a tall rock's corners over a cell one walks on were set down to the floor one by one, so the rock
hung in long pointed shreds. Only a wall's foot is held to the walking height. A made-up piece through the importer's own two steps."""
import unittest

import gf2glb
import import_letsgo_field as field

WALK = 1.0


def bent(points, floor_v=frozenset()):
    """`points` [(x, y, z)] of one floor-and-wall part, bent on a cell one walks on everywhere (weight 1) whose floor the model already holds at WALK."""
    t = (lambda x, z: WALK, lambda x, z: 1.0, {(0, 0)}, lambda x, z: (0.0, 0.0))
    bend = lambda x, z, y, floor: field.terrace_bend(x, z, y, floor, t, lambda qx, qz: WALK, 1.0, 0.0, 0.0, 0.0)
    return [round(p[1], 3) for p in gf2glb.bent_positions(points, [0] * len(points), {0: 0.0}, {0}, bend, floor_v)]


class TerraceBend(unittest.TestCase):
    def test_a_tall_rock_over_a_walked_cell_keeps_every_corner(self):
        rock = [(0.0, 4.9, 0.0), (0.2, 2.6, 0.1), (0.1, 1.8, 0.2)]
        self.assertEqual(bent(rock), [4.9, 2.6, 1.8])

    def test_a_walls_foot_is_still_held_to_the_walking_height(self):
        self.assertEqual(bent([(0.0, 1.3, 0.0), (0.1, 0.4, 0.0)]), [1.0, 0.4])

    def test_a_floor_vertex_lands_on_the_walking_height(self):
        self.assertEqual(bent([(0.0, 2.4, 0.0)], {0}), [1.0])


if __name__ == "__main__":
    unittest.main()
