import os
import tempfile
import unittest

import gf2glb
import scene_pieces as P


def scene_with_parts(parts):
    """A made scene (glb): one node a part, each a box `(width, depth)` cells wide at the given centre, under a root node."""
    g = gf2glb.GLB()
    g.j["materials"].append(dict(name="m"))
    g.j["nodes"].append(dict(name="letsgo_root", children=list(range(1, len(parts) + 1))))
    for i, (name, (cx, cz), (w, d)) in enumerate(parts):
        pos = [((cx - w / 2) * 100.0, 0.0, (cz - d / 2) * 100.0), ((cx - w / 2) * 100.0, 80.0, (cz + d / 2) * 100.0),
               ((cx + w / 2) * 100.0, 80.0, (cz + d / 2) * 100.0), ((cx + w / 2) * 100.0, 0.0, (cz - d / 2) * 100.0)]
        g.j["meshes"].append(dict(name=name, primitives=[dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True)),
                                                               indices=g.acc([0, 1, 2, 0, 2, 3], "SCALAR", 5125, 34963), material=0)]))
        g.j["nodes"].append(dict(name=name, mesh=i))
    g.j["scenes"][0]["nodes"] = [0]
    for k in ("textures", "images"):
        if not g.j[k]:
            del g.j[k]
    path = os.path.join(tempfile.mkdtemp(), "s.glb")
    g.save(path)
    return path


KINDS = {"table": {"letsgo": ["table", "desk"]}, "crates": {"letsgo": ["box", "container"]}, "barrel": {"letsgo": ["container"]}, "porthole": {"letsgo": [], "made": "porthole"}}


class TakePieces(unittest.TestCase):
    def test_a_firered_table_cell_takes_the_scenes_table_part_nearest_its_size(self):
        path = scene_with_parts([("table02", (30, 4), (1.0, 1.0)), ("table_big", (40, 4), (3.0, 2.0)), ("shipchair01", (31, 4), (0.5, 0.5))])
        boxes = P.node_boxes(path)
        self.assertEqual(sorted(boxes), ["shipchair01", "table02", "table_big"])
        self.assertEqual(P.footprint(boxes["table02"]), (1.0, 1.0))
        plan = [{"kind": "table", "cells": [[8, 7]], "size": [0.92, 0.92]}, {"kind": "table", "cells": [[12, 7]], "size": [2.8, 2.0]}]
        taken, listed = P.take(plan, KINDS, boxes)
        self.assertEqual([(t["cells"], t["part"]) for t in taken], [([[8, 7]], "table02"), ([[12, 7]], "table_big")], "each table cell takes the table part nearest its own size")
        self.assertEqual(listed, [])

    def test_a_piece_with_no_part_of_its_kind_in_the_scene_is_listed_not_guessed(self):
        path = scene_with_parts([("table02", (30, 4), (1.0, 1.0))])
        plan = [{"kind": "barrel", "cells": [[14, 5]], "size": [0.92, 0.92]}, {"kind": "porthole", "cells": [[18, 12]], "size": [1, 1]},
                {"kind": "table", "cells": [[8, 7]], "size": [0.92, 0.92]}]
        taken, listed = P.take(plan, KINDS, P.node_boxes(path))
        self.assertEqual([t["part"] for t in taken], ["table02"])
        self.assertEqual([(x["kind"], x["cells"]) for x in listed], [("barrel", [[14, 5]]), ("porthole", [[18, 12]])])
        self.assertIn("no part of this scene", listed[0]["why"])
        self.assertIn("names no part", listed[1]["why"])

    def test_size_cost_is_the_ratio_of_each_side(self):
        self.assertEqual(P.size_cost((1.0, 1.0), (1.0, 1.0)), 0.0)
        self.assertEqual(P.size_cost((2.0, 1.0), (1.0, 1.0)), 1.0)
        self.assertEqual(P.size_cost((0.5, 1.0), (1.0, 1.0)), 1.0)
        self.assertEqual(P.size_cost((0.0, 1.0), (1.0, 1.0)), float("inf"))


if __name__ == "__main__":
    unittest.main()
