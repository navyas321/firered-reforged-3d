import os
import tempfile
import unittest

import gf2glb
import scene_pieces as P


def scene_with_parts(parts, uv=False):
    """A made scene (glb): one node a part, each a box `(width, depth)` cells wide at the given centre, under a root node. `uv`: each part also carries
    picture coordinates (one per cell), which the deck rule's fill needs."""
    g = gf2glb.GLB()
    g.j["materials"].append(dict(name="m"))
    g.j["nodes"].append(dict(name="letsgo_root", children=list(range(1, len(parts) + 1))))
    for i, (name, (cx, cz), (w, d)) in enumerate(parts):
        pos = [((cx - w / 2) * 100.0, 0.0, (cz - d / 2) * 100.0), ((cx - w / 2) * 100.0, 80.0, (cz + d / 2) * 100.0),
               ((cx + w / 2) * 100.0, 80.0, (cz + d / 2) * 100.0), ((cx + w / 2) * 100.0, 0.0, (cz - d / 2) * 100.0)]
        attributes = dict(POSITION=g.acc(pos, "VEC3", minmax=True))
        if uv:
            attributes["TEXCOORD_0"] = g.acc([(p[0] / 100.0, p[2] / 100.0) for p in pos], "VEC2")
        g.j["meshes"].append(dict(name=name, primitives=[dict(attributes=attributes,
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

    def test_a_part_inside_the_scale_bound_comes_before_a_nearer_one_outside_it(self):
        """furn-fill-true-size (C iv): a piece 0.92 wide takes the part it is laid on at 0.5 to 1.25, not a nearer one that would be stretched or crushed."""
        path = scene_with_parts([("table_small", (30, 4), (0.7, 0.7)), ("table_long", (40, 4), (1.8, 1.8))])
        taken, _ = P.take([{"kind": "table", "cells": [[8, 7]], "size": [0.92, 0.92]}], KINDS, P.node_boxes(path))
        self.assertEqual(taken[0]["part"], "table_long")
        # with none inside the bound, the nearest in size as before
        path = scene_with_parts([("table_a", (30, 4), (0.5, 0.5)), ("table_b", (40, 4), (6.0, 6.0))])
        taken, _ = P.take([{"kind": "table", "cells": [[8, 7]], "size": [0.92, 0.92]}], KINDS, P.node_boxes(path))
        self.assertEqual(taken[0]["part"], "table_a")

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


class KindsMustBeKnown(unittest.TestCase):
    def test_a_plan_kind_missing_from_the_kinds_table_stops_with_its_name(self):
        with self.assertRaisesRegex(P.PiecesError, "the plan's kind 'sofa' is not in room-kinds.json"):
            P.take([{"kind": "sofa", "cells": [[1, 1]], "size": [1.0, 1.0]}], KINDS, {})

    def test_a_plan_with_no_kinds_table_stops_instead_of_listing_every_piece(self):
        import import_letsgo_rooms as R
        with self.assertRaisesRegex(P.PiecesError, "room-kinds.json's kinds were not given"):
            R.deck_pieces("scene.glb", "dest", "SSAnne_Deck", [{"kind": "table", "cells": [[1, 1]], "size": [1.0, 1.0]}], None, print)


class CutPieceKeepsItsPictureNumbers(unittest.TestCase):
    """ssanne-deck-pictures: the deck tables named Texture3 in a file that held one texture: cut_part renumbered a material's glTF texture indices and left
    its Let's Go extras (lg.tex, lg.cloud) as they were in the scene."""

    def scene_with_four_pictures(self):
        from PIL import Image
        d = tempfile.mkdtemp()
        g = gf2glb.GLB()
        ids = []
        for k in range(4):
            Image.new("RGBA", (2, 2), (k * 60, 10, 10, 255)).save(os.path.join(d, f"t{k}.png"))
            ids.append(g.image(os.path.join(d, f"t{k}.png")))
        g.j["materials"].append(dict(name="m", pbrMetallicRoughness=dict(baseColorTexture=dict(index=ids[2])),
                                     extras=dict(lg=dict(tex=[ids[2], -1, ids[3], -1, -1, -1], cloud=ids[1]))))
        pos = [(0.0, 0.0, 0.0), (0.0, 80.0, 100.0), (100.0, 80.0, 100.0), (100.0, 0.0, 0.0)]
        g.j["meshes"].append(dict(name="table", primitives=[dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True)),
                                                                 indices=g.acc([0, 1, 2, 0, 2, 3], "SCALAR", 5125, 34963), material=0)]))
        g.j["nodes"] += [dict(name="letsgo_root", children=[1]), dict(name="table", mesh=0)]
        g.j["scenes"][0]["nodes"] = [0]
        path = os.path.join(d, "s.glb")
        g.save(path)
        return path

    def test_every_texture_number_in_a_cut_pieces_materials_is_one_the_file_holds_and_names_the_same_picture(self):
        src = self.scene_with_four_pictures()
        sj, sb = P._read_glb(src)
        dst = os.path.join(tempfile.mkdtemp(), "t.glb")
        P.cut_part(src, "table", dst)
        j, _ = P._read_glb(dst)
        lg = j["materials"][0]["extras"]["lg"]
        held = len(j.get("textures", []))
        used = [t for t in lg["tex"] if t >= 0] + [lg["cloud"]] + [j["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["index"]]
        self.assertTrue(all(0 <= t < held for t in used), (used, held))
        smat = sj["materials"][0]["extras"]["lg"]
        for new, old in ((lg["tex"][0], smat["tex"][0]), (lg["tex"][2], smat["tex"][2]), (lg["cloud"], smat["cloud"])):
            self.assertEqual(j["images"][j["textures"][new]["source"]]["name"] if "name" in j["images"][0] else new, sj["images"][sj["textures"][old]["source"]]["name"] if "name" in sj["images"][0] else new)
        self.assertEqual(lg["tex"][1], -1)
        self.assertEqual(lg["tex"][0], j["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["index"], "the same picture is the same texture")


class WriterRefusesAMissingTexture(unittest.TestCase):
    def test_a_file_whose_material_names_a_texture_it_does_not_hold_is_not_written(self):
        j = dict(asset=dict(version="2.0"), textures=[dict(source=0)], materials=[dict(extras=dict(lg=dict(tex=[3, -1])))])
        with self.assertRaises(SystemExit):
            P._write_glb(os.path.join(tempfile.mkdtemp(), "x.glb"), j, b"")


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
                         {"kind": "table", "cells": [[8, 7]], "part": "table02", "at": [8.0, 7.0], "turn": 0, "scale": 0.46})
        wide = {"kind": "table", "cells": [[12, 7], [13, 7]], "size": [1.84, 0.92], "part": "t"}
        self.assertEqual(P.place(wide, {"footprint": (2.0, 1.0), "height": 1.0})["at"], [12.5, 7.0])

    def test_a_scene_turned_a_quarter_meets_firereds_cells_with_its_sides_swapped(self):
        """A part 1 wide and 2 deep in the scene stands 2 wide and 1 deep once the scene is turned a quarter: it takes the 2 x 1 table, not the 1 x 2 one,
        and scales to fit 2 x 1 at full size; the entry carries the turn the game gives the piece."""
        path = scene_with_parts([("table_tall", (30, 4), (1.0, 2.0)), ("table_wide", (40, 4), (2.0, 1.0))])
        boxes = P.node_boxes(path)
        self.assertEqual(P.footprint(boxes["table_tall"], 90), (2.0, 1.0))
        self.assertEqual(P.footprint(boxes["table_tall"], 180), (1.0, 2.0))
        plan = [{"kind": "table", "cells": [[12, 7], [13, 7]], "size": [2.0, 1.0]}]
        self.assertEqual([t["part"] for t in P.take(plan, KINDS, {"table_tall": boxes["table_tall"]}, 90)[0]], ["table_tall"])
        self.assertEqual(P.take(plan, KINDS, {"table_tall": boxes["table_tall"]}, 0)[0][0]["footprint"], [1.0, 2.0])
        entry = P.place({"kind": "table", "cells": [[12, 7], [13, 7]], "size": [2.0, 1.0], "part": "table_tall"}, {"footprint": (1.0, 2.0), "height": 0.8}, 90)
        self.assertEqual((entry["turn"], entry["scale"]), (90, 1.0))
        with self.assertRaises(P.PiecesError):
            P.footprint(boxes["table_tall"], 45)

    def test_a_scene_with_a_node_transform_stops_named_not_boxed_wrongly(self):
        path = scene_with_parts([("table02", (30, 4), (1.0, 1.0))])
        j, blob = P._read_glb(path)
        j["nodes"][1]["translation"] = [100.0, 0.0, 0.0]
        P._write_glb(path, j, blob)
        with self.assertRaisesRegex(P.PiecesError, "node 'table02' carries a transform"):
            P.node_boxes(path)
        with self.assertRaisesRegex(P.PiecesError, "node 'table02' carries a transform"):
            P.cut_part(path, "table02", os.path.join(tempfile.mkdtemp(), "x.glb"))


class MadeDeckPieces(unittest.TestCase):
    def test_every_listed_piece_of_the_decks_plan_is_made_and_turned_to_its_side(self):
        import import_letsgo_rooms as R
        path = scene_with_parts([("table02", (30, 4), (1.0, 1.0))])
        dest = tempfile.mkdtemp()
        kinds = dict(KINDS, **{"cabin door": {"class": "wall", "letsgo": [], "made": "door"}, "crates": {"class": "piece", "letsgo": ["box"]}})
        plan = [{"kind": "porthole", "cells": [[18, 12]], "size": [1, 1], "side": "east"}, {"kind": "cabin door", "cells": [[2, 3]], "size": [1, 1], "side": "north"},
                {"kind": "crates", "cells": [[15, 12], [15, 13]], "size": [0.92, 1.92], "side": "north"}]
        out = R.deck_pieces(path, dest, "SSAnne_Deck", plan, kinds, lambda *a: None)
        self.assertEqual([(e["kind"], e["part"], e["turn"], e["scale"]) for e in out],
                         [("porthole", "made:porthole", 90, 1.0), ("cabin door", "made:door", 180, 1.0), ("crates", "made:crate", 180, 1.0)])
        self.assertTrue(all(os.path.exists(os.path.join(dest, os.path.basename(e["path"]))) for e in out))
        self.assertEqual(out[2]["at"], [15.0, 12.5])

    def test_a_piece_with_no_depth_hangs_on_its_cells_face_not_in_its_middle(self):
        """The S.S. Anne's cabin doors (BUG-eb16ea34): made, and half a cell inside the cabin's wall, so the doorway showed no door."""
        import import_letsgo_rooms as R
        path = scene_with_parts([("table02", (30, 4), (1.0, 1.0))])
        dest = tempfile.mkdtemp()
        kinds = dict(KINDS, **{"cabin door": {"class": "wall", "letsgo": [], "made": "door"}})
        plan = [{"kind": "cabin door", "cells": [[17, 8]], "size": [1.0, 0.0], "side": "west"}, {"kind": "porthole", "cells": [[18, 12]], "size": [1.0, 0.0], "side": "south"}]
        out = R.deck_pieces(path, dest, "SSAnne_Deck", plan, kinds, lambda *a: None)
        self.assertEqual({e["kind"]: e["at"] for e in out}, {"cabin door": [16.46, 8], "porthole": [18, 12.54]})

    def test_a_kind_found_nowhere_is_made_by_the_name_its_kind_gives(self):
        import import_letsgo_rooms as R
        self.assertEqual([R.made_how_for(k) for k in ("first-aid box", "barrel", "crates", "boxes", "records machine", "statue", "cupboard")],
                         ["firstaid", "barrel", "crate", "crate", "machine", "statue", "cabinet"])
        self.assertEqual(R.made_how_for("elevator door"), "elevator")
        out = os.path.join(tempfile.mkdtemp(), "lift.glb")
        size, ys = R.elevator_door_piece(out, 3.0, 1.0)
        lo, hi = R.glb_box(out)
        self.assertTrue(2.5 < hi[0] - lo[0] <= 3.0 + 1e-6 and 2.0 < ys[1] < 2.3, (lo, hi))
        for how in ("barrel", "crate", "block"):
            out = os.path.join(tempfile.mkdtemp(), how + ".glb")
            size, ys = {"barrel": R.barrel_piece, "crate": R.crate_piece, "block": R.block_piece}[how](out, 1.0, 2.0)
            lo, hi = R.glb_box(out)
            self.assertLessEqual(hi[0] - lo[0], 1.0 + 1e-6, how)
            self.assertLessEqual(hi[2] - lo[2], 2.0 + 1e-6, how)
            self.assertAlmostEqual(ys[0], 0.0, places=6)
            self.assertTrue(0.8 < ys[1] < 1.2, (how, ys))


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
                          ("table", [[12, 7]], "table_big", [12.0, 7.0], "letsgo/rooms/SSAnne_Deck_piece_01_table.glb"),
                          ("barrel", [[14, 5]], "made:barrel", [14.0, 5.0], "letsgo/rooms/SSAnne_Deck_made_00_barrel.glb")],
                         "furn-made-by-rule: the barrel the scene has no part for is made by rule on its cell, never left out")
        self.assertTrue(all(os.path.exists(os.path.join(dest, os.path.basename(e["path"]))) for e in out))
        self.assertTrue(any("barrel at [[14, 5]]" in x and "made by rule (barrel)" in x for x in lines))
        self.assertIn("rooms: SSAnne_Deck: census: FireRed pieces drawn 3 of 3 (1 made by rule)", lines)
        self.assertEqual([e["turn"] for e in out], [0, 0, 0])
        self.assertEqual([e["scale"] for e in out if e["part"].startswith("made:")], [1.0], "a made piece is in cells already")
        turned = R.deck_pieces(path, dest, "SSAnne_Deck", [{"kind": "table", "cells": [[8, 7], [9, 7]], "size": [2.0, 3.0]}], KINDS, lines.append, 90)
        self.assertEqual([(e["part"], e["turn"], e["scale"]) for e in turned], [("table_big", 90, 1.0)],
                         "the 3 x 2 part, turned a quarter, is 2 x 3 in FireRed's frame: it fits the 2 x 3 piece at full size")

    def test_a_porthole_and_a_crate_the_scene_has_no_part_for_are_made_on_their_cells(self):
        import import_letsgo_rooms as R
        path = scene_with_parts([("table02", (30, 4), (1.0, 1.0))])
        dest = tempfile.mkdtemp()
        plan = [{"kind": "porthole", "cells": [[3, 2]], "size": [1.0, 1.0], "side": "north"}, {"kind": "crates", "cells": [[5, 6], [6, 6]], "size": [2.0, 1.0], "side": "east"}]
        out = R.deck_pieces(path, dest, "SSAnne_Deck", plan, KINDS, lambda x: None, 90)
        self.assertEqual([(e["kind"], e["part"], e["at"], e["turn"], e["scale"], e["source"]) for e in out],
                         [("porthole", "made:porthole", [3.0, 2.0], 180, 1, "made:porthole"), ("crates", "made:crate", [5.5, 6.0], 90, 1.0, "made:crate")],
                         "a made piece turns to its row's side and not by the scene's turn (90 here): a porthole on a north wall faces north")
        j, _ = P._read_glb(os.path.join(dest, "SSAnne_Deck_made_01_crates.glb"))
        acc = [a for a in j["accessors"] if "min" in a and len(a["min"]) == 3]
        self.assertTrue(acc and max(a["max"][0] for a in acc) - min(a["min"][0] for a in acc) > 1.5, "the crate fills its two cells, not one")

    def test_every_part_a_piece_was_taken_from_is_left_out_of_the_whole_scene_whatever_its_kind(self):
        import json
        import struct
        import import_letsgo_rooms as R
        path = scene_with_parts([("box_a", (30, 4), (1.0, 1.0)), ("table02", (40, 4), (1.0, 1.0))])
        self.assertEqual(R.leave_out_nodes(path, names={"box_a"}), ["box_a", "table02"], "the table by the regex, the box by being taken")
        data = open(path, "rb").read()
        j = json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])
        self.assertEqual([n["name"] for n in j["nodes"] if "mesh" in n], [])


    def test_scene_room_cuts_after_the_turn_is_known_and_leaves_every_taken_part_out_of_the_whole_scene(self):
        """The order of scene_room (the scene as converted is kept, the loose furniture left out, the fit gives the turn, the pieces are cut from the kept
        scene with that turn, the parts they were cut from are left out too, the scene's hash is of the final file), with the Let's Go conversion replaced
        by a made scene of the same shape."""
        import hashlib
        import json
        import struct
        from unittest import mock
        import import_letsgo_rooms as R
        made = scene_with_parts([("table_tall", (30, 4), (1.0, 2.0)), ("box_a", (40, 4), (1.0, 1.0)), ("shipchair01", (50, 4), (0.5, 0.5))])
        import shutil

        def convert(mdl, texdir, dst, root=None, **kw):
            shutil.copyfile(made, dst)
        dest, work = tempfile.mkdtemp(), tempfile.mkdtemp()
        plan = [{"kind": "table", "cells": [[12, 7], [13, 7]], "size": [2.0, 1.0]}, {"kind": "crates", "cells": [[14, 5]], "size": [1.0, 1.0]}]
        room = {"map": "SSAnne_Deck", "letsgo": "t006r03/t006r0306_00", "scene_turn": 90, "scene_at": [0, 0, 0]}
        # No walkable cell: this test is about the pieces, and the deck rule's rule 1 (ground under every walkable cell) stops a scene with no ground part
        # over a walkable cell, which this made scene does not have.
        fr = {"tiles": ["####"], "cells": [0, 0, 0, 0]}
        lines = []
        with mock.patch.object(R.gf2glb, "convert", convert), mock.patch.object(R, "textures_for", lambda *a, **k: None):
            entry = R.scene_room("romfs", room, fr, dest, work, lines.append, plan=plan, kinds=KINDS)
        self.assertEqual([(e["part"], e["turn"]) for e in entry["deck_pieces"]], [("table_tall", 90), ("box_a", 90)],
                         "the pieces are cut with the room's own turn and the 1 x 2 part stands 2 x 1 in FireRed's frame")
        self.assertEqual(entry["deck_pieces"][0]["scale"], 1.0)
        scene = os.path.join(dest, "SSAnne_Deck_scene.glb")
        data = open(scene, "rb").read()
        j = json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])
        self.assertEqual([n["name"] for n in j["nodes"] if "mesh" in n], [], "the table by the regex, the chair by the regex, the box because a piece was cut from it")
        self.assertEqual(entry["scene"]["sha256"], hashlib.sha256(data).hexdigest(), "the hash is of the file left out")
        whole = os.path.join(work, "SSAnne_Deck_whole.glb")
        self.assertEqual([n for n in P.node_boxes(whole) if n != "letsgo_root"], ["table_tall", "box_a", "shipchair01"], "the whole scene as converted is kept for the cut")
        self.assertTrue(all(os.path.exists(os.path.join(dest, os.path.basename(e["path"]))) for e in entry["deck_pieces"]))

    def test_a_cell_only_a_cut_out_part_covered_is_filled_with_ground_and_counted_covered(self):
        """The deck rule's rule 1 after the pieces are cut: the crate's part (a name the loose-furniture rule does not take) was ground over its cell; once it is left out of the whole scene the cell has none,
        so the fill lays ground there and the read-back census is 0 (the fill had used the ground from before the cut and left it open)."""
        import shutil
        from unittest import mock
        import import_letsgo_rooms as R
        made = scene_with_parts([("floor_a", (0, 0), (0.8, 0.8)), ("box_a", (1, 0), (0.8, 0.8))], uv=True)

        def convert(mdl, texdir, dst, root=None, **kw):
            shutil.copyfile(made, dst)
        dest, work = tempfile.mkdtemp(), tempfile.mkdtemp()
        plan = [{"kind": "crates", "cells": [[1, 0]], "size": [1.0, 1.0]}]
        room = {"map": "SSAnne_Deck", "letsgo": "t006r03/t006r0306_00", "scene_turn": 0, "scene_at": [0, 0, 0]}
        fr = {"tiles": [".."], "cells": [0, 0]}
        lines = []
        with mock.patch.object(R.gf2glb, "convert", convert), mock.patch.object(R, "textures_for", lambda *a, **k: None):
            entry = R.scene_room("romfs", room, fr, dest, work, lines.append, plan=plan, kinds=KINDS)
        self.assertEqual([e["part"] for e in entry["deck_pieces"]], ["box_a"])
        self.assertEqual(entry["scene"]["filled"], [[1, 0]], "the cell of the cut-out crate part is filled")
        self.assertEqual(entry["scene"]["without_ground"], 0, "read back from the written file: every walkable cell has ground")



def scene_with_group(name, boxes):
    """A made scene shaped like the deck's: a NAMED group node holding one unnamed child that draws one mesh of several separate boxes
    (`boxes`: [(centre, (width, depth), y0, y1)] in cells)."""
    g = gf2glb.GLB()
    g.j["materials"].append(dict(name="m"))
    pos, idx = [], []
    for (cx, cz), (w, d), y0, y1 in boxes:
        n = len(pos)
        pos += [((cx - w / 2) * 100.0, y0 * 100.0, (cz - d / 2) * 100.0), ((cx - w / 2) * 100.0, y1 * 100.0, (cz + d / 2) * 100.0),
                ((cx + w / 2) * 100.0, y1 * 100.0, (cz + d / 2) * 100.0), ((cx + w / 2) * 100.0, y0 * 100.0, (cz - d / 2) * 100.0)]
        idx += [n, n + 1, n + 2, n, n + 2, n + 3]
    g.j["meshes"].append(dict(name="x", primitives=[dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True)),
                                                       indices=g.acc(idx, "SCALAR", 5125, 34963), material=0)]))
    g.j["nodes"] += [dict(name="letsgo_root", children=[1]), dict(name=name, children=[2]), dict(mesh=0)]
    g.j["scenes"][0]["nodes"] = [0]
    for k in ("textures", "images"):
        if not g.j[k]:
            del g.j[k]
    path = os.path.join(tempfile.mkdtemp(), "s.glb")
    g.save(path)
    return path


class OneThingOfAGroup(unittest.TestCase):
    def test_the_decks_tables_are_one_table_each_not_the_whole_group_crushed_into_a_cell(self):
        """BUG-4c6bdbff: `t006r0301_00_ship_table_group` draws four tables, each 1.24 cells, in ONE mesh over 7.5 x 11.8 cells. Each of FireRed's
        table cells on SSAnne_Deck got the whole group at scale 0.0778: eight white feet on the floor."""
        import import_letsgo_rooms as R
        tables = [(9.5, 8.35), (14.2, -0.55), (15.8, 10.0), (10.8, 1.0)]
        boxes = []
        for x, z in tables:
            boxes += [((x, z), (1.24, 1.23), 0.61, 0.68), ((x, z), (0.81, 0.81), 0.02, 0.07), ((x, z), (0.13, 0.14), 0.06, 0.68)]
        path = scene_with_group("t006r0301_00_ship_table_group", boxes)
        dest = tempfile.mkdtemp()
        plan = [{"kind": "table", "cells": [c], "size": [0.92, 0.92]} for c in ([8, 7], [12, 7], [10, 12])]
        out = R.deck_pieces(path, dest, "SSAnne_Deck", plan, KINDS, lambda m: None)
        self.assertEqual(len(out), 3)
        for e in out:
            self.assertGreaterEqual(e["scale"], P.FILL_BOUND[0], "a table is laid at a table's size, never crushed")
            j, _ = P._read_glb(os.path.join(dest, os.path.basename(e["path"])))
            a = j["accessors"][j["meshes"][0]["primitives"][0]["attributes"]["POSITION"]]
            self.assertAlmostEqual((a["max"][0] - a["min"][0]) / 100, 1.24, places=2)
            self.assertAlmostEqual((a["max"][2] - a["min"][2]) / 100, 1.23, places=2)
            self.assertEqual(a["count"], 12, "one table: its top, its foot and its leg")
            self.assertEqual(j["accessors"][j["meshes"][0]["primitives"][0]["indices"]]["count"], 18)

    def test_a_part_of_one_thing_keeps_its_name(self):
        path = scene_with_group("table02", [((3, 4), (1.0, 1.0), 0.6, 0.7), ((3, 4), (0.2, 0.2), 0.0, 0.7)])
        self.assertEqual(sorted(n for n in P.node_boxes(path) if n != "letsgo_root"), ["table02"])

class DeckBackdrop(unittest.TestCase):
    def test_the_decks_backdrop_cards_are_left_out_and_its_sea_and_ship_stay(self):
        """BUG-eb16ea34: `back_plane1..5` are light cards up to 100 cells tall, the backdrop of Let's Go's fixed camera; behind the player they stood as
        a dark panel with straight edges in the sky, and threw a flat plate of shade on the sea."""
        import import_letsgo_rooms as R
        names = ["back_plane1", "back_plane4", "back_plane5", "umi_panel", "umi_side", "body_white"]
        path = scene_with_parts([(n, (10 * i, 0), (2.0, 2.0)) for i, n in enumerate(names)])
        self.assertEqual(sorted(R.leave_out_nodes(path)), ["back_plane1", "back_plane4", "back_plane5"])

    def test_the_word_glass_takes_the_drinking_glasses_never_the_ships_windows(self):
        """`glass2` (the superstructure's windows, 33 cells long) and `glassframe` (the hull's frames, 49 cells) were left out with the glasses on the
        tables: FireRed's deck stood with holes where Let's Go's ship has its windows."""
        import import_letsgo_rooms as R
        path = scene_with_parts([("glass5", (16, 1), (0.7, 0.7)), ("glass13", (11, 1), (0.3, 0.3)), ("glass2", (33, 5), (33.0, 16.0)), ("glassframe", (27, 5), (49.5, 16.2))])
        self.assertEqual(sorted(R.leave_out_nodes(path)), ["glass13", "glass5"])

if __name__ == "__main__":
    unittest.main()
