"""water-pass-speed: the answers kept for a node path (is_door_node, is_sign_node) and the inlined union-find (world_fit._components) are the old arithmetic."""
import os
import random
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import scenery_kinds  # noqa: E402
import world_fit  # noqa: E402


def door_old(path):
    segs = [s.lower() for s in path.split('/')]
    return any(k in s for s in segs for k in scenery_kinds.table()['door_nodes'])


def sign_old(path):
    segs = [s.lower() for s in path.split('/')]
    return any(k in s for s in segs for k in scenery_kinds.table()['sign_nodes'])


def components_old(n, polys):
    parent = list(range(n))

    def find(v):
        while parent[v] != v:
            parent[v] = parent[parent[v]]
            v = parent[v]
        return v
    for f in polys:
        for t in range(0, len(f) - 2, 3):
            a = find(f[t])
            for v in (f[t + 1], f[t + 2]):
                r = find(v)
                if r != a:
                    parent[r] = a
    out = {}
    for v in range(n):
        out.setdefault(find(v), []).append(v)
    return sorted(out.values(), key=min)


class NodeAnswers(unittest.TestCase):
    PATHS = ['', 'a', 'road/doorway01_com/x', 'Road/INNDOOR', 'bldg/sign_board/post', 'cave/mouth_gate', 'a/b/c', 'door', 'x/Sign', 'tree/leaf', 'town/gate01_group']

    def test_every_path_answers_as_the_old_scan_did_asked_twice(self):
        for _ in range(2):
            for p in self.PATHS:
                self.assertEqual(scenery_kinds.is_door_node(p), door_old(p), p)
                self.assertEqual(scenery_kinds.is_sign_node(p), sign_old(p), p)

    def test_a_table_with_other_names_starts_the_answers_over(self):
        real = scenery_kinds.table()
        names = real['door_nodes']
        self.assertEqual(scenery_kinds.is_door_node('zzz/special'), False)
        try:
            real['door_nodes'] = ['special']
            self.assertEqual(scenery_kinds.is_door_node('zzz/special'), True, 'the list of names was replaced: no old answer is kept')
        finally:
            real['door_nodes'] = names
        self.assertEqual(scenery_kinds.is_door_node('zzz/special'), False)


class Components(unittest.TestCase):
    def test_random_meshes_give_the_old_lists(self):
        rng = random.Random(7)
        for _ in range(400):
            n = rng.randint(0, 50)
            polys = [[rng.randrange(n) for _ in range(rng.choice([0, 2, 3, 4, 6, 9, 10, 31]))] for _ in range(rng.randint(0, 3))] if n else [[]]
            self.assertEqual(world_fit._components(n, polys), components_old(n, polys), (n, polys))

    def test_a_grid_and_many_islands(self):
        def grid(w, h, off=0):
            f = []
            for j in range(h - 1):
                for i in range(w - 1):
                    a = off + j * w + i
                    f += [a, a + 1, a + w, a + 1, a + w + 1, a + w]
            return f
        self.assertEqual(world_fit._components(2500, [grid(50, 50)]), components_old(2500, [grid(50, 50)]))
        polys = [sum([grid(4, 4, k * 16) for k in range(100)], [])]
        self.assertEqual(world_fit._components(1700, polys), components_old(1700, polys))


if __name__ == '__main__':
    unittest.main()
