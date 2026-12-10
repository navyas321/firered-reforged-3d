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
        self.assertEqual(sorted(n for n in boxes if n != "letsgo_root"), ["shipchair01", "table02", "table_big"])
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


class CutPieces(unittest.TestCase):
    def test_a_part_is_cut_out_whole_and_centred_on_its_cell(self):
        path = scene_with_parts([("table02", (30, 4), (1.0, 1.0)), ("shipchair01", (31, 4), (0.5, 0.5))])
        dst = os.path.join(tempfile.mkdtemp(), "table.glb")
        cut = P.cut_part(path, "table02", dst)
        self.assertEqual(cut, {"footprint": (1.0, 1.0), "height": 0.8})
        j, blob = P._read_glb(dst)
        self.assertEqual([n["name"] for n in j["nodes"] if "mesh" in n], ["table02"], "only the part is in the piece: the chair is not")
        self.assertEqual(len(j["meshes"]), 1)
        self.assertEqual(j["nodes"][0]["scale"], [0.01, 0.01, 0.01], "the piece is in cells")
        self.assertEqual(j["nodes"][1]["translation"], [-3000.0, 0.0, -400.0], "the footprint's middle (30, 4) goes to the origin, the lowest point to y = 0")
        self.assertEqual(j["accessors"][j["meshes"][0]["primitives"][0]["attributes"]["POSITION"]]["count"], 4)
        self.assertEqual(len(j["materials"]), 1)

    def test_a_named_group_holding_unnamed_mesh_nodes_is_one_part(self):
        import gf2glb
        g = gf2glb.GLB()
        g.j["materials"].append(dict(name="m"))
        for i, (cx, w) in enumerate(((10, 1.0), (12, 1.0))):
            pos = [((cx - w / 2) * 100.0, 0.0, 0.0), ((cx - w / 2) * 100.0, 80.0, 100.0), ((cx + w / 2) * 100.0, 80.0, 100.0), ((cx + w / 2) * 100.0, 0.0, 0.0)]
            g.j["meshes"].append(dict(name=f"h{i}", primitives=[dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True)),
                                                                     indices=g.acc([0, 1, 2, 0, 2, 3], "SCALAR", 5125, 34963), material=0)]))
        g.j["nodes"] += [dict(name="letsgo_root", children=[1]), dict(name="ship_table_group", children=[2, 3]), dict(name="", mesh=0), dict(name="e4", mesh=1)]
        g.j["scenes"][0]["nodes"] = [0]
        for k in ("textures", "images"):
            if not g.j[k]:
                del g.j[k]
        path = os.path.join(tempfile.mkdtemp(), "g.glb")
        g.save(path)
        boxes = P.node_boxes(path)
        self.assertEqual(P.footprint(boxes["ship_table_group"]), (3.0, 1.0), "the group's box holds both unnamed meshes under it")
        taken, listed = P.take([{"kind": "table", "cells": [[8, 7]], "size": [2.8, 0.92]}], KINDS, boxes)
        self.assertEqual([t["part"] for t in taken], ["ship_table_group"])
        cut = P.cut_part(path, "ship_table_group", os.path.join(tempfile.mkdtemp(), "t.glb"))
        self.assertEqual(cut["footprint"], (3.0, 1.0))

    def test_a_part_the_scene_does_not_hold_stops_the_cut(self):
        path = scene_with_parts([("table02", (30, 4), (1.0, 1.0))])
        with self.assertRaises(SystemExit):
            P.cut_part(path, "barrel01", os.path.join(tempfile.mkdtemp(), "x.glb"))

    def test_a_piece_is_placed_by_firereds_cell_and_fits_its_own_size(self):
        piece = {"kind": "table", "cells": [[8, 7]], "size": [0.92, 0.92], "part": "table02"}
        self.assertEqual(P.place(piece, {"footprint": (1.0, 2.0), "height": 0.8}),
                         {"kind": "table", "cells": [[8, 7]], "part": "table02", "at": [8.0, 7.0], "scale": 0.46})
        wide = {"kind": "table", "cells": [[12, 7], [13, 7]], "size": [1.84, 0.92], "part": "t"}
        self.assertEqual(P.place(wide, {"footprint": (2.0, 1.0), "height": 1.0})["at"], [12.5, 7.0])


class DeckPiecesThroughTheImporter(unittest.TestCase):
    def test_the_importers_deck_pieces_cut_what_the_scene_has_and_list_what_it_has_not(self):
        import import_letsgo_rooms as R  # needs the importer's own packages (lz4, Pillow)
        path = scene_with_parts([("table02", (30, 4), (1.0, 1.0)), ("table_big", (40, 4), (3.0, 2.0))])
        dest = tempfile.mkdtemp()
        plan = [{"kind": "table", "cells": [[8, 7]], "size": [0.92, 0.92]}, {"kind": "barrel", "cells": [[14, 5]], "size": [0.92, 0.92]},
                {"kind": "table", "cells": [[12, 7]], "size": [2.8, 2.0]}]
        lines = []
        out = R.deck_pieces(path, dest, "SSAnne_Deck", plan, KINDS, lines.append)
        self.assertEqual([(e["kind"], e["cells"], e["part"], e["at"], e["path"]) for e in out],
                         [("table", [[8, 7]], "table02", [8.0, 7.0], "letsgo/rooms/SSAnne_Deck_piece_00_table.glb"),
                          ("table", [[12, 7]], "table_big", [12.0, 7.0], "letsgo/rooms/SSAnne_Deck_piece_01_table.glb")])
        self.assertTrue(all(os.path.exists(os.path.join(dest, os.path.basename(e["path"]))) for e in out))
        self.assertTrue(any("NO PART for barrel at [[14, 5]]" in x for x in lines))
        self.assertIn("rooms: SSAnne_Deck: census: FireRed pieces drawn 2 of 3", lines)


if __name__ == "__main__":
    unittest.main()
