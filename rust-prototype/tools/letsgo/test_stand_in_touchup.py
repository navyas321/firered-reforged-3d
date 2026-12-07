import unittest
import area_rules, stand_in_census as c


def part(key, kind, ys):
    tri = [('m_floor' if kind == 'floorbldg' else 'm', [(0, y, 0), (1, y, 0), (0, y, 1)]) for y in ys]
    return dict(key=key, group=key[0], first=key[1], kind=kind, tris=tri)


class StandInTouchUp(unittest.TestCase):
    def test_buried_parts_and_the_censuses(self):
        flat = lambda x, z: 10.0
        parts = [part((0, 0), 'bldg', [9.0, 9.5]),       # floor wholly under the ground: taken
                 part((0, 1), 'bldg', [9.0, 12.0]),      # a wall crossing it: kept
                 part((0, 2), 'door', [9.0, 9.5]),       # the door: never taken
                 part((0, 3), 'floorbldg', [9.0, 11.0])]  # a floor crossing the ground: taken, a floor is never drawn
        got = area_rules.buried_parts(parts, (0, 0), (0, 0), 1.0, 0.0, flat)
        self.assertEqual(got, {(0, 0), (0, 3)})
        # the same census on triangles: the floor is under, the wall crosses
        tris = [('n', 'floor', t) for _, t in parts[0]['tris']] + [('n', 'wall', t) for _, t in parts[1]['tris']]
        r = c.below_ground(tris, flat)
        self.assertTrue(r['floor'][1] <= c.EPS and r['floor'][2] > 0)
        self.assertTrue(r['wall'][1] > 1 and r['wall'][2] > 0)
        # a loose quad is an open sheet, a closed tetrahedron is not
        quad = [('n', 'leaf', [(0, 0, 0), (1, 0, 0), (0, 1, 0)]), ('n', 'leaf', [(1, 0, 0), (1, 1, 0), (0, 1, 0)])]
        a, b, d, e = (0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)
        tetra = [('n', 'box', t) for t in ([a, b, d], [a, b, e], [a, d, e], [b, d, e])]
        self.assertTrue(c.open_share(quad) > c.OPEN_SHARE)
        self.assertEqual(c.open_share(tetra), 0.0)
        self.assertTrue(area_rules.is_sheet_material('doorway01_com') and area_rules.is_sheet_material('cavegate01_02_com'))
        self.assertFalse(area_rules.is_sheet_material('bldg_pc_wall01_com'))


if __name__ == '__main__':
    unittest.main()
