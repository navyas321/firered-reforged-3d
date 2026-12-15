"""BUG-dea40d13 (the deck-chair part): the S.S. Anne deck scene's ship chairs are loose furniture (S8.3) and are left out of the scene.
Let's Go names them t006r0301_00_ship_chair_001..006, each a hash-named mesh under it. The first test needs no game files; the second
reads the last room import's deck scene (ROOMS_MANIFEST / ROOMS_ASSETS, else this clone's assets), else it is skipped.
usage: python tools/letsgo/test_room_deck_chairs.py"""
import json
import os
import struct
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)


def glb_nodes(path):
    data = open(path, "rb").read()
    return json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])["nodes"]


def chair_meshes(nodes):
    """The nodes under a ship chair (by Let's Go's name, with or without the underscore) that still draw a mesh."""
    under, out = set(), []

    def mark(i):
        under.add(i)
        for c in nodes[i].get("children", []):
            mark(c)
    for i, nd in enumerate(nodes):
        if "shipchair" in nd.get("name", "").lower().replace("_", ""):
            mark(i)
    return sorted(nodes[i].get("name", "") for i in under if "mesh" in nodes[i])


class DeckChairs(unittest.TestCase):
    def test_lets_go_s_ship_chairs_are_left_out_of_the_deck_scene(self):
        import gf2glb
        import import_letsgo_rooms as R
        g = gf2glb.GLB()
        shapes = [("t006r0301_00_ship_floor_001", [(0.0, 0.0, 0.0), (1000.0, 0.0, 500.0), (500.0, 0.0, 250.0)]),
                  ("c019ee2f7322d5274a105a5", [(3000.0, 0.0, 0.0), (3050.0, 89.0, 50.0), (3025.0, 30.0, 25.0)]),
                  ("e5995dfe0a5a00459bf76e9540", [(4000.0, 0.0, 0.0), (4050.0, 89.0, 50.0), (4025.0, 30.0, 25.0)])]
        for k, (name, pos) in enumerate(shapes):
            g.j["meshes"].append(dict(name=name, primitives=[dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True)))]))
        # the floor, then the chair group: two chairs, each a node with a hash-named mesh under it, as Let's Go's deck has them
        g.j["nodes"] = [dict(name="t006r0301_00_ship_floor_001", mesh=0),
                        dict(name="t006r0301_00_ship_chair_group", children=[2, 4]),
                        dict(name="t006r0301_00_ship_chair_001", children=[3]), dict(name="c019ee2f7322d5274a105a5", mesh=1),
                        dict(name="t006r0301_00_ship_chair_005", children=[5]), dict(name="e5995dfe0a5a00459bf76e9540", mesh=2)]
        g.j["scenes"][0]["nodes"] = [0, 1]
        for key in ("textures", "images"):
            if not g.j[key]:
                del g.j[key]
        path = os.path.join(tempfile.mkdtemp(), "deck.glb")
        g.save(path)
        self.assertEqual(sorted(R.leave_out_nodes(path)), ["c019ee2f7322d5274a105a5", "e5995dfe0a5a00459bf76e9540"])
        nodes = glb_nodes(path)
        self.assertEqual(chair_meshes(nodes), [], "no ship chair draws a mesh")
        self.assertEqual([n["name"] for n in nodes if "mesh" in n], ["t006r0301_00_ship_floor_001"], "the deck's floor stays")

    def test_the_last_imports_deck_scene_draws_no_ship_chair(self):
        manifest = next((p for p in (os.environ.get("ROOMS_MANIFEST"), os.path.join(PROTO, "assets", "letsgo", "rooms", "rooms.json")) if p and os.path.exists(p)), None)
        if manifest is None:
            self.skipTest("no room import here")
        deck = json.load(open(manifest, encoding="utf-8"))["rooms"].get("SSAnne_Deck")
        if not deck or "scene" not in deck:
            self.skipTest("the import has no S.S. Anne deck scene")
        base = os.environ.get("ROOMS_ASSETS") or os.path.join(PROTO, "assets")
        nodes = glb_nodes(os.path.join(base, deck["scene"]["path"]))
        self.assertTrue(any("ship_chair" in n.get("name", "") for n in nodes), "the deck scene holds Let's Go's ship chairs")
        self.assertEqual(chair_meshes(nodes), [], "a ship chair is still drawn in the deck scene")


if __name__ == "__main__":
    unittest.main()
