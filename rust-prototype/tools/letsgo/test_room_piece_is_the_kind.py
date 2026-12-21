"""ROOM-PIECES-1221 K1, K2, K6, K7: the rooms importer takes a piece only when it is the kind. Made-up models of a few boxes, no game files.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_room_piece_is_the_kind.py"""
import json
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as R  # noqa: E402


def box_cols(x0, x1, y0, y1):
    return {0: [(x0, y0, 0.0), (x1, y0, 0.0), (x0, y1, 20.0)]}


def model(parts, folder="r025pc01"):
    """A model whose bones are `parts` = [(name, material name, top in Let's Go units)]; each part is one triangle from the floor to its top."""
    with tempfile.TemporaryDirectory() as romfs:
        os.makedirs(os.path.join(romfs, "bin", "field", "model", folder))
        open(os.path.join(romfs, "bin", "field", "model", folder, folder + "_00.gfbmdl"), "wb").close()
        real = R.gfbmdl.load
        bones = [{"name": "root", "parent": -1}] + [{"name": n, "parent": 0} for n, _, _ in parts]
        R.gfbmdl.load = lambda data: {"bones": bones, "groups": [], "meshes": [], "materials": [{"name": m, "shader": ""} for _, m, _ in parts]}
        try:
            mdl = R.Model(romfs, folder + "/" + folder + "_00")
        finally:
            R.gfbmdl.load = real
    tops = {i + 1: t for i, (_, _, t) in enumerate(parts)}

    def triangles(bs, drop=()):
        out = []
        for b in bs:
            if b in tops:
                out.append((b - 1, (0, 1, 2), {0: [(0.0, 0.0, 0.0), (40.0, 0.0, 0.0), (0.0, tops[b], 20.0)]}, [(0.0, 0.0, 1.0)] * 3))
        return out
    mdl.triangles = triangles
    return mdl


def names(mdl, words, device=False, scene=False):
    return sorted(mdl.name(o) for _, o, _ in mdl.find_candidates(words, False, (), device, scene))


def test_a_pack_code_in_a_name_is_no_word_of_the_kind():
    mdl = model([("com_pc_obj", "wall01", 200.0), ("t002pc01_table01_base_1", "wood01", 90.0), ("pc01_1", "pc01", 130.0)])
    assert names(mdl, ["pc"]) == ["pc01_1"]
    assert "pc" not in R.hit_tokens("com_pc_obj", "r025pc01") and "pc" not in R.hit_tokens("t002pc01_table01_base_1", "r025pc01")
    assert "pc" in R.hit_tokens("pc01_1", "r025pc01") and "pc" in R.hit_tokens("bm_pc01_1", "r025pc01") and "map" in R.hit_tokens("com_pc_map_01", "r025pc01")
    assert "com_pc_obj" in names(mdl, ["pc"], scene=True), 'a released room keeps what it had (scene)'


def test_a_device_holds_a_screen_and_stands_0_7_high():
    low = model([("chair01_x", "chair01", 40.0)])
    assert names(low, ["chair"]) == ["chair01_x"] and names(model([("pc01_x", "bm_chair02", 40.0)]), ["pc"], device=True) == []
    tall = model([("pc02_x", "screen01_a", 130.0)])
    assert names(tall, ["pc"], device=True) == ["pc02_x"]
    not_tall = model([("pc03_x", "screen01_a", 60.0)])
    assert names(not_tall, ["pc"], device=True) == [], 'a screen under 0.7 high is not the device'
    assert not_tall.turned_down and 'K2' in not_tall.turned_down[0][1]


def test_a_kind_with_no_candidate_names_what_was_turned_down():
    mdl = model([("pc03_x", "wood01", 130.0)])
    assert names(mdl, ["pc"], device=True) == [] and mdl.turned_down[0][0] == "pc03_x"
    src = open(os.path.join(HERE, "import_letsgo_rooms.py"), encoding="utf-8").read()
    assert "ROOM-PIECES K6" in src and '"fill"' in src, 'no piece: the cells are fill cells (blocks of the wall)'


def test_a_first_aid_box_outside_a_center_is_none():
    table = json.load(open(os.path.join(HERE, "..", "..", "room-kinds.json"), encoding="utf-8"))["kinds"]
    assert table["first-aid box"]["letsgo"] == []
    mdl = model([("first_aid_box01", "box01", 100.0)])
    assert names(mdl, table["first-aid box"]["letsgo"]) == []


def test_a_room_with_no_computer_of_its_own_takes_the_named_one():
    table = json.load(open(os.path.join(HERE, "..", "..", "room-kinds.json"), encoding="utf-8"))["kinds"]
    for kind in ("PC", "computer"):
        assert table[kind]["named"] == ["r025r01/r025r0101_00:pc01_1+bm_desk02_1"]
    room = dict(letsgo="r011g0102/r011g0102_00", building="gate")
    places = R.search_places(room, "r011g0102", ["r011g0102"], [], lambda f: [], table["PC"]["named"])
    order = [p for p, _ in places]
    assert order[:3] == ["own room", "field kit", "named piece"], 'the room\'s own piece comes first, so a room with its own computer keeps it'
    assert dict(places)["named piece"] == table["PC"]["named"]


def test_a_pinned_piece_is_not_judged_again():
    mdl = model([("com_pc_obj", "wall01", 200.0)])
    assert names(mdl, ["pc"], device=False, scene=True) == ["com_pc_obj"]
