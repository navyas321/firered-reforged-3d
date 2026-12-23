"""Design own rooms, T1 and T2: the floor one walks, and the wall of the storey one stands in. Made-up models with the lab's and the Center's
names and boxes; no game file."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pytest
import import_letsgo_rooms as R  # noqa: E402

U = 100.0


class Made:
    """Parts as flat or upright rectangles: (name, material, four corners in cells)."""

    def __init__(self, parts, materials=("floor",)):
        self.parts = parts
        self.m = {"bones": [{"name": p[0], "parent": -1} for p in parts], "materials": [{"name": n, "shader": n} for n in materials]}
        self.box = None

    def triangles(self, bones, drop=()):
        out = []
        for b in bones:
            for mi, corners in self.parts[b][1]:
                v = [tuple(c * U for c in p) for p in corners]
                along = [0.0, v[1][0] - v[0][0] + v[1][2] - v[0][2]]
                uv = [(0.0, 0.0), (abs(along[1]) / U, 0.0), (abs(along[1]) / U, (v[2][1] - v[1][1]) / U), (0.0, (v[2][1] - v[1][1]) / U)]
                out += [(mi, f, {0: v, 3: uv}, None) for f in ((0, 1, 2), (0, 2, 3))]
        return out

    def extent(self, bones):
        pts = [t[2][0][v] for t in self.triangles(bones) for v in t[1]]
        return tuple((min(p[i] for p in pts), max(p[i] for p in pts)) for i in range(3)) if pts else None

    def under(self, i):
        return [i]

    def surface(self, word):
        return next((i for i, p in enumerate(self.parts) if p[0].startswith(word)), None)


def flat(x0, x1, z0, z1, y=0.0, mi=0):
    return (mi, [(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)])


def test_the_floor_is_the_part_one_walks_on():
    # The lab: the gallery over the room has the larger box; the floor one walks lies at 0.
    lab = Made([("floor02", [flat(-2.0, 11.1, 0.0, 12.0, 3.0)]), ("floor01", [flat(1.0, 11.0, 1.0, 12.0)])])
    parts = R.floor_parts_of(lab)
    assert R.own_room.floor_part(lab, parts) == 1
    assert R.room_box(lab) == ((1.0 * U, 11.0 * U), (1.0 * U, 12.0 * U))
    # The Center: the rim's box is the larger, the tiles have the more area.
    rim = [flat(0.0, 11.3, 0.0, 1.0), flat(0.0, 1.0, 1.0, 11.3)]
    center = Made([("floor_01", rim), ("floor_03", [flat(0.3, 10.9, 0.3, 10.3)])])
    assert R.own_room.floor_part(center, R.floor_parts_of(center)) == 1


def upright(x0, x1, y0, y1, z, mi):
    """A face on the north edge line, facing the room."""
    return (mi, [(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)])


def west(x, z0, z1, y0, y1, mi):
    return (mi, [(x, y0, z1), (x, y0, z0), (x, y1, z0), (x, y1, z1)])


def east(x, z0, z1, y0, y1, mi):
    return (mi, [(x, y0, z0), (x, y0, z1), (x, y1, z1), (x, y1, z0)])


def shell(y0, y1, mi, back=0.0):
    return [upright(0.0, 10.0, y0, y1, back, mi), west(0.0, 0.0, 11.0, y0, y1, mi), east(10.0, 0.0, 11.0, y0, y1, mi)]


PICTURES = ("lower", "frame01", "upper", "shelf01", "tomb01", "elevator01", "paint", "flame01_x", "bm_comlight01_01", "wall01_com_pc", "frame01_t001r03")


def measured(tmp_path, monkeypatch, parts, folder="r000"):
    for n in PICTURES:
        (tmp_path / (n + ".png")).write_bytes(b"")
    monkeypatch.setattr(R.gf2glb, "choose", lambda shader, mat, m, a, b: (shader, None))
    monkeypatch.setattr(R.gf2glb, "tex_name", lambda m, mat, shader: shader)
    monkeypatch.setattr(R, "see_through", lambda mat, model=None, texdir=None: False)
    room = Made([("floor01", [flat(0.0, 10.0, 0.0, 11.0)])] + parts, PICTURES)
    room.folder = folder
    return R.wall_texture(room, str(tmp_path))[0], R.wall_trim(room, str(tmp_path))


def test_the_wall_is_measured_on_the_storey_one_stands_in(tmp_path, monkeypatch):
    # The lab: a wainscot 0..0.83, the wall over it 0.81..2.96, and the gallery's wall, higher up and set back beyond the floor box.
    wall, trim = measured(tmp_path, monkeypatch, [("wall1_1", shell(0.81, 2.96, 0)), ("d90825", shell(0.0, 0.83, 1)), ("wall2", shell(3.3, 7.0, 2, back=-1.5))])
    assert wall == "lower", "not the gallery's, though it is higher and larger"
    assert [(t["texture"], t["band"], t["post"]) for t in trim] == [("frame01", [0.0, 0.83], 0)]


def test_a_shelf_along_the_wall_is_no_wall(tmp_path, monkeypatch):
    wall, _ = measured(tmp_path, monkeypatch, [("wall1", shell(0.0, 3.0, 6)), ("bm_shelf17", [upright(0.0, 10.0, 0.0, 2.9, 0.2, 3), upright(0.0, 10.0, 0.0, 2.9, 0.3, 3)])])
    assert wall == "paint"


def test_a_tomb_is_no_wall(tmp_path, monkeypatch):
    wall, _ = measured(tmp_path, monkeypatch, [("wall1", shell(0.0, 3.0, 6)), ("a1b2c3", [upright(0.0, 9.0, 0.0, 3.0, 0.2, 4)] * 3)])
    assert wall == "paint", "a hash-named part in a tomb's material is a thing"


def test_an_elevators_door_is_no_wall(tmp_path, monkeypatch):
    # not a word of any kind: its own picture, but it runs along under half of the side.
    wall, trim = measured(tmp_path, monkeypatch, [("wall1", shell(0.0, 3.0, 6)), ("door01", [upright(4.0, 6.0, 0.0, 3.0, 0.1, 5)] * 4)])
    assert wall == "paint" and trim is None


def test_a_room_fits_its_model_by_both_scales():
    def fits(sx, sz):
        return R.own_room.fit(((0.0, 10 * U), (0.0, 10 * U)), ((0.0, 10 * sx), (0.0, 10 * sz)), U) is not None
    assert fits(1.30, 1.09) and fits(1.07, 0.88) and fits(1.33, 0.94), "D-1364: RED's ground floor fits"
    assert not fits(0.65, 0.80) and not fits(1.4, 0.8)
    (sx, sz), lay = R.own_room.fit(((0.99 * U, 11.0 * U), (1.0 * U, 12.0 * U)), ((0.0, 13.0), (1.0, 13.0)), U)
    assert lay(11.0 * U, 1.0 * U) == (13.0, 1.0)


def test_a_thing_has_its_materials_word():
    assert "table" in R.own_room.words(R.tokens("balltables"), "table01_t001r0301")
    assert "counter" in R.own_room.words(R.tokens("fb2558c0"), "counter02_t002pc01")


def test_the_twin_is_by_word_place_and_size_over_the_whole_room():
    def run(kind, words, *cells):
        return {"kind": kind, "words": words, "class": "piece", "cells": list(cells)}

    def thing(words, x0, x1, z0, z1):
        return {"words": words, "class": "piece", "box": ((x0, x1), (z0, z1))}
    runs = [run("computer", ["pc"], (0, 1), (1, 1), (2, 1), (3, 1)), run("desk", ["desk"], (4, 1), (5, 1)),
            run("lab machine", ["machine"], (1, 4), (2, 4), (1, 5), (2, 5)), run("table", ["table"], (8, 4), (9, 4), (10, 4))]
    # the ball machine is a `machine` by name and material, at its place; the monitor is the one `pc`; the tea table stands far off.
    things = [thing({"machine"}, 1.2, 3.0, 4.0, 5.8), thing({"desk"}, 4.0, 6.0, 1.0, 1.7), thing({"pc"}, 11.0, 12.7, 6.0, 6.6),
              thing({"table"}, 8.2, 10.5, 4.0, 5.0), thing({"table"}, 1.0, 2.0, 11.0, 12.0)]

    def cost(t, r):
        (x0, x1), _ = t["box"]
        return abs((x1 - x0) - len({c for c, _ in r["cells"]}))
    assert R.own_room.twins(runs, things, cost) == {0: 2, 1: 1, 2: 0, 3: 3}
    both = [run("plant", ["plant"], (0, 12)), run("plant", ["plant"], (12, 12)), run("statue", ["plant"], (6, 6))]
    assert R.own_room.twins(both, [thing({"plant"}, 0.0, 1.0, 12.0, 13.0)], cost) == {0: 0, 1: 0}, "one kind's runs share a thing; another kind does not get it"


def test_a_frame_is_a_band_only_where_it_runs_along_a_side(tmp_path, monkeypatch):
    # the old runner-up rule's room: a wall 8 wide with a second picture beside it. A fifth of the area made it the wall's trim; now it must run
    # along half a side.
    def second(width):
        return measured(tmp_path, monkeypatch, [("wall1", [upright(0.0, 10.0, 0.0, 3.0, 0.0, 6)]), ("d1e2f3", [upright(0.0, width, 0.5, 1.5, 0.05, 0)])])[1]
    assert second(2.0) is None
    assert [(t["texture"], t["band"]) for t in second(10.0)] == [("lower", [0.5, 1.5])]


def test_a_machine_is_cut_to_its_cells():
    # the lab's: body and balls 1.8 x 1.6 in the middle of cables reaching 3.6 deep, on cells 2 x 2: at its own size in a window on the body.
    how, window = R.own_room.fit_to_cells((1.8, 3.6), (1.92, 1.92), [(0.0, 1.8, 1.0, 2.6, 10.0), (0.2, 0.4, 0.0, 3.6, 1.0)])
    assert how == "window" and window[1][0] <= 1.0 and window[1][1] >= 2.6 - 1e-9, window
    assert R.own_room.fit_to_cells((2.2, 1.1), (1.92, 0.92), [(0, 2.2, 0, 1.1, 1.0)])[0] == "whole"
    spread = [(x, x + 0.5, 0.0, 0.5, 1.0) for x in (0.0, 2.0, 4.0, 6.0, 8.0)]
    assert R.own_room.fit_to_cells((8.5, 0.5), (1.0, 1.0), spread) == ("made", None)


def test_a_pin_gives_way_only_to_the_rooms_own_thing():
    assert R.own_room.pin_or_twin("lab:desk", "lab:desk", True) == "lab:desk"
    assert R.own_room.pin_or_twin("ship:picture", "lab:poster", True) == "lab:poster"
    assert R.own_room.pin_or_twin("ship:picture", None, False) == "ship:picture"
    assert R.own_room.pin_or_twin("lab:desk", "lab:shelf", False) == "lab:desk"


def test_no_shell_floor_over_floor_signs_or_in_a_gym():
    assert R.room_shell.shell_floor_allowed("PalletTown_ProfessorOaksLab", ["floor", "table"])
    assert not R.room_shell.shell_floor_allowed("ViridianCity_Gym", ["floor"])
    assert not R.room_shell.shell_floor_allowed("RocketHideout_B2F", ["floor", "spin arrow"])


def test_a_side_is_straight_only_with_nothing_open_beyond_it_and_is_cut_at_its_ways():
    box = ((0.0, 15.0), (1.0, 9.0))
    assert R.room_shell.straight_side(box, "N", lambda x, z: False)
    assert not R.room_shell.straight_side(box, "W", lambda x, z: (x, z) in ((-1, 4), (0, 4)))      # a way out of the floor
    assert R.room_shell.beside_ways(15.0, [(7.0, 9.0)]) == [(0.0, 7.0), (9.0, 15.0)]
    assert R.room_shell.beside_ways(4.0, [(0.0, 1.0), (3.0, 4.0)]) == [(1.0, 3.0)]


def test_nothing_of_lets_go_stands_over_a_walked_cell():
    walked = {(2, 2), (3, 2)}

    def blocked(x, z):
        return (x, z) not in walked
    assert R.own_room.stands_on_blocked(((0.0, 1.9), (2.0, 3.0)), blocked, set())
    assert not R.own_room.stands_on_blocked(((1.5, 2.5), (2.0, 3.0)), blocked, set())
    assert not R.own_room.stands_on_blocked(((0.0, 1.0), (2.0, 3.0)), blocked, {(0, 2)})


def test_a_hung_thing_slides_the_least_way_onto_free_wall():
    assert R.own_room.slide_onto(13.0, 1.0, 5.5, [(5.0, 6.0)]) in (4.5, 6.5)
    assert R.own_room.slide_onto(13.0, 2.0, 3.0, []) == 3.0
    assert R.own_room.slide_onto(3.0, 2.0, 1.5, [(1.0, 2.0)]) is None


def test_a_flame_or_a_light_is_no_wall_even_where_no_side_has_one(tmp_path, monkeypatch):
    # no face lies along a side of the floor box: the faces at the bounds that reach up, but never a thing's picture.
    def stand(mi, z, x1):
        return (mi, [(x1, 0.0, z), (0.0, 0.0, z), (0.0, 3.0, z), (x1, 3.0, z)])
    for thing in (7, 8):
        wall, _ = measured(tmp_path, monkeypatch, [("d1", [stand(6, 0.0, 4.0)]), ("d2", [stand(thing, 0.0, 9.0)])])
        assert wall == "paint"


def test_a_tall_body_rides_on_its_low_platform():
    base = ((96, 305), (1, 51), (99, 508))
    others = {"body": ((110, 287), (49, 271), (155, 508)), "beside": ((299, 383), (0, 34), (343, 467)), "hung": ((110, 150), (120, 150), (155, 200))}
    assert R.own_room.riders(base, others, U) == ["body"]


def test_a_picture_with_no_repeat_up_the_wall_is_no_wall(tmp_path, monkeypatch):
    # Route 22's gate: a backdrop mapped as one stretched row ran the side and won the wall, and the room's import stopped on it.
    real = R.wall_rates

    def rates(faces):
        span, up = real(faces)
        if any(f.picture == "paint" for f in faces):
            up["paint"] = [0.0]
        return span, up
    monkeypatch.setattr(R, "wall_rates", rates)
    wall, _ = measured(tmp_path, monkeypatch, [("wall1", shell(0.0, 3.0, 0)), ("wall2", shell(0.0, 3.0, 6)), ("wall3", shell(0.0, 3.0, 6, back=0.1))])
    assert wall == "lower"


def test_a_header_on_top_of_the_wall_is_a_band_and_not_the_wall(tmp_path, monkeypatch):
    # The Mart (BUG-2a2af189): the wall 0..2, a dark header 2..3 standing a little proud on top of it, a glass cooler 1.9 high before it.
    header = [upright(0.0, 10.0, 2.02, 3.0, 0.6, 2), west(0.6, 0.0, 11.0, 2.02, 3.0, 2), east(9.4, 0.0, 11.0, 2.02, 3.0, 2)]
    wall, trim = measured(tmp_path, monkeypatch, [("wall_01", shell(0.0, 2.0, 0)), ("wall_02", header), ("a1b2", [upright(4.0, 6.0, 0.0, 1.9, 0.2, 6)] * 2)])
    assert wall == "lower"
    assert [(t["texture"], t["band"]) for t in trim or []] == [("upper", [2.02, 3.0])]


def test_a_cooler_without_its_word_is_found_by_its_place():
    # The Mart's glass cooler (BUG-2a2af189) wears objset03: no word of a fridge. It stands where FireRed has the drinks fridge.
    cells = [(4, 1), (5, 1), (6, 1)]
    parts = {"cooler": (((4.3, 6.2), (1.0, 1.5)), 1.9), "mat": (((4.2, 6.6), (1.0, 2.0)), 0.05), "far": (((8.0, 9.5), (1.0, 1.5)), 1.9), "wall": (((0.0, 11.0), (0.7, 6.0)), 2.0)}
    assert R.own_room.stands_in(cells, parts) == "cooler"
    assert R.own_room.stands_in([(1, 6)], parts) is None


def test_the_marts_take_their_own_things_and_shell():
    assert all(R.own_room_named(n) for n in ("ViridianCity_Mart", "SevenIsland_Mart", "PalletTown_ProfessorOaksLab"))
    assert R.own_room_named("CeladonCity_DepartmentStore_2F"), "every room (D-1373)"


def test_a_poster_flat_on_the_wall_is_drawn_with_its_side_whatever_part_holds_it():
    # The Mart's three posters (BUG-2a2af189) are faces of large parts that also hold the goods out on the floor.
    def tri(points):
        return (0, (0, 1, 2), {0: points}, None)
    poster = tri([(2 * U, 1 * U, 1.0 * U), (3 * U, 1 * U, 1.0 * U), (3 * U, 2 * U, 1.0 * U)])
    goods = tri([(5 * U, 1 * U, 3.0 * U), (6 * U, 1 * U, 3.0 * U), (6 * U, 2 * U, 3.0 * U)])
    low = tri([(2 * U, 0.0, 1.0 * U), (3 * U, 0.0, 1.0 * U), (3 * U, 0.3 * U, 1.0 * U)])
    got = R.room_shell.flat_on_wall([poster, goods, low], 2, 0.5 * U, 0.0, 2.8 * U, U)
    assert got == [poster]


def test_a_wall_thing_of_firereds_that_the_shell_shows_is_not_borrowed_too():
    spans = {"N": [(1.6, 4.0, {"window"})]}
    assert R.room_shell.shown_on("window", [(2, 0), (2, 1)], spans, ((0, 11), (1, 8)))
    assert not R.room_shell.shown_on("window", [(8, 0)], spans, ((0, 11), (1, 8)))


@pytest.mark.parametrize("kind, words", [("window", {"clock"}), ("window", {"picture"}), ("town map", {"picture"}), ("town map", set()), ("porthole", {"window"}),
                                         ("cabin door", {"window"}), ("elevator door", {"window"}), ("back doorway", {"picture"}), ("floor sign", {"picture"})])
def test_only_a_part_of_the_same_kind_stands_for_firereds_wall_thing(kind, words):
    # review-1700 M1: a clock or a dustbin over the window's cells is not the window, and nothing stands for a door.
    assert not R.room_shell.shown_on(kind, [(2, 0)], {"N": [(0.0, 11.0, words)]}, ((0, 11), (1, 8)))


def test_a_sliver_over_a_cell_does_not_stand_for_it():
    assert not R.room_shell.shown_on("window", [(2, 0)], {"N": [(2.8, 4.0, {"window"})]}, ((0, 11), (1, 8)))


def test_no_room_loses_a_wall_thing_to_a_part_of_another_kind():
    """Over all the rooms' plans: a clock along every side removes no wall thing anywhere, and no door or doorway is removed by any part."""
    proto = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
    with open(os.path.join(proto, "room-plans.json"), encoding="utf-8") as f:
        plans = json.load(f)["rooms"]
    with open(os.path.join(proto, "room-kinds.json"), encoding="utf-8") as f:
        kinds = json.load(f)["kinds"]
    everything = set().union(*(set(k.get("letsgo", [])) for k in kinds.values()), {"clock", "window"})
    checked = 0
    for name, plan in plans.items():
        for p in plan:
            if kinds.get(p["kind"], {}).get("class") != "wall":
                continue
            cells = [tuple(c) for c in p["cells"]]
            box = ((-1, 200), (1, 200))
            for words in ({"clock"}, everything) if "door" in p["kind"] else ({"clock"},):
                spans = {side: [(-10.0, 300.0, words)] for side in "NWE"}
                assert not R.room_shell.shown_on(p["kind"], cells, spans, box), (name, p["kind"], words)
                checked += 1
    assert len(plans) >= 250 and checked > 500, (len(plans), checked)


def test_the_cells_behind_a_counter_are_no_walked_cells():
    # The Mart's back desk, till and wall shelves stand behind the counter, where the player never comes.
    walk = {(x, y) for x in range(5) for y in range(5)} - {(x, 2) for x in range(3)} - {(3, 0), (3, 1), (3, 2)}
    got = R.own_room.reached(walk, [(4, 4)])
    assert (4, 0) in got and (0, 4) in got and (0, 0) not in got and (2, 1) not in got


def _face(side, at, wall, picture="p", area=1.0):
    pts = [(at, 0.0, 0.0), (at, 100.0, 0.0), (at, 0.0, 100.0)] if side in "WE" else [(0.0, 0.0, at), (100.0, 0.0, at), (0.0, 100.0, at)]
    return R.room_shell.Face(picture, area, 0.0, 100.0, side, (0.0, 100.0), 0, False, (0, 1, 2), {0: pts}, wall)


def test_the_wall_is_read_on_the_parts_called_wall_first():
    wall, shelf = _face("N", 50.0, True), _face("N", 0.0, False)
    assert R.room_shell.wall_first([wall, shelf]) == [wall]
    assert R.room_shell.wall_first([shelf]) == [shelf]


def test_the_inner_box_stands_where_the_wall_faces_do():
    # The Marts' floor runs half a cell under the walls.
    faces = [_face("W", 50.0, True), _face("N", 50.0, True), _face("E", 90.0, False), _face("N", 0.0, False, area=9.0)]
    assert R.room_shell.inner_box(((0.0, 600.0), (0.0, 400.0)), faces) == ((50.0, 600.0), (50.0, 400.0))


def test_a_row_names_the_parts_of_a_thing_with_no_word():
    # The Mart's fridge: nothing of it is called a fridge or a vending machine (BUG-2a2af189).
    names = {1: ["f8b4fd999", "objset03_flame"], 2: ["f2d58090", "objset03_bottle"], 3: ["a5b19893", "shelf01_com"]}
    assert R.own_room.parts_named(names, ["objset03"]) == [1, 2]
    assert R.scoped(json.load(open(os.path.join(os.path.dirname(__file__), "..", "..", "room-kinds.json"), encoding="utf-8"))["kinds"]["drinks fridge"], "ViridianCity_Mart")["own_parts"] == ["objset03"]


def test_a_thing_keeps_its_corner_in_a_room_twice_as_wide():
    # N3: a model 6 x 6, FireRed 12 x 6: no fit; each thing keeps its distance to its two nearest walls, its own size.
    lay, fits = R.own_room.outlines(((0, 6 * U), (0, 6 * U)), ((0, 12), (0, 6)), U)
    assert not fits
    assert lay((4 * U, 5 * U), (1 * U, 1.5 * U)) == ((10, 11), (1, 1.5)), "one cell from the north-east corner"
    assert lay((2.5 * U, 3.5 * U), (2.5 * U, 3.5 * U)) == ((5.5, 6.5), (2.5, 3.5)), "the middle stays the middle"


def test_a_room_that_fits_is_laid_by_its_fit():
    lay, fits = R.own_room.outlines(((0, 6 * U), (0, 6 * U)), ((0, 6), (0, 6)), U)
    assert fits and lay((1 * U, 2 * U), (3 * U, 4 * U)) == ((1, 2), (3, 4))


def test_a_gates_counter_is_the_gates_own():
    # Every gate's model has its own counter (counter01_com_gate); elsewhere a counter is laid by the furniture rule.
    assert R.own_counter("Route11_EastEntrance_1F") and R.own_counter("Route2_ViridianForest_SouthEntrance")
    assert not R.own_counter("ViridianCity_Mart") and not R.own_counter("UndergroundPath_Route5Entrance")


def test_an_own_window_on_the_side_stands_for_firereds():
    assert R.room_shell.hangs({"c8cd", "window"}) and R.room_shell.hangs({"poster"}) and not R.room_shell.hangs({"bookshelf"})


def test_one_part_of_three_counters_gives_each_run_its_bar():
    lumps = [(1.0, 4.0, 3.0, 3.5, 1), (4.0, 11.0, 3.0, 3.5, 1), (1.0, 6.0, 7.5, 8.0, 1), (6.5, 7.0, 10.0, 12.0, 1)]
    lay = lambda xs, zs: (xs, zs)
    assert R.own_room.bar_on([(x, 3) for x in range(2, 11)], lumps, lay) == ((1.0, 11.0), (3.0, 3.5))
    south = [(x, 9) for x in range(1, 8)]
    assert R.own_room.bar_on(south, [(1.0, 6.0, 9.0, 9.5, 1), (6.5, 7.0, 10.0, 12.0, 1)], lay, [[(7, 10), (7, 11)]]) == ((1.0, 6.0), (9.0, 9.5)), "the stub is the other run's"
    assert R.own_room.bar_on([(7, 10), (7, 11)], lumps, lay) == ((6.5, 7.0), (10.0, 12.0))
    assert R.own_room.bar_on([(2, 20)], lumps, lay) is None


def test_a_sheet_wall_is_laid_once_along_a_side():
    assert R.is_sheet(6.0) and R.is_sheet(4.0) and not R.is_sheet(1.4)


def test_a_thing_with_a_kinds_word_on_a_stand_makes_the_stand_that_kind():
    # Rival's house: the TV rides on its stand, and no run took the stand: two TVs stood in the room, FireRed's borrowed one and the own one on a wall.
    found = [(41, None, {"shelf"}), (43, None, {"tv"})]
    assert R.own_room.words_carried(41, found, {41: [44]}, lambda b: {43: [43, 44], 41: [41, 42]}[b]) == {"shelf", "tv"}
    assert R.own_room.words_carried(43, found, {41: [44]}, lambda b: [b]) == {"tv"}


def test_a_field_of_a_floor_is_laid_at_true_size_from_the_doors_axis():
    # N1: a room that does not fit. A field 2 x 2 cells, one cell right of the model's middle and one from the door's wall; FireRed's door at column 4.
    model = ((0, 8 * U), (0, 6 * U))
    got = R.own_room.from_door(((5 * U, 7 * U), (3 * U, 5 * U)), model, ((0, 14), (0, 9)), [(4, 8)], U)
    assert got == ((5.5, 7.5), (6, 8))
    assert R.own_room.from_door(((0, U), (0, U)), model, ((0, 14), (0, 9)), [], U) == ((3, 4), (3, 4)), "no way: the floor's middle"


def test_a_centers_wall_and_the_labs_wainscot_are_no_things(tmp_path, monkeypatch):
    # review 1696 M1: "wall01_com_pc" holds the PC's word only as the pack's code, and "frame" is a picture's word.
    wall, trim = measured(tmp_path, monkeypatch, [("wall01_com_pc", shell(0.81, 2.96, 9)), ("frame01_t001r03", shell(0.0, 0.83, 10))], folder="t002pc01")
    assert wall == "wall01_com_pc"
    assert [t["texture"] for t in trim] == ["frame01_t001r03"]


def test_the_floor_one_walks_may_lie_over_height_zero():
    # review 1696 M2: Indigo's Center, the League's rooms: the hall 0.2 up, a door strip at 0.
    hall = Made([("floor_door", [flat(4.0, 6.0, 11.0, 12.0)]), ("floor22", [flat(1.0, 11.0, 1.0, 11.0, 0.2)]), ("floor_up", [flat(0.0, 12.0, 0.0, 12.0, 3.0)])])
    assert [i for i, _ in R.floor_parts_of(hall)] == [1]


def test_an_open_cell_off_the_floor_is_not_in_its_box():
    # review 1696 M3: (1, 0) is open in every Center and joined to nothing.
    floor = {(x, y) for x in range(2, 6) for y in range(1, 4)} | {(0, 0)}
    assert R.own_room.joined(floor) == floor - {(0, 0)}


def test_a_sides_wall_stands_at_its_own_plane():
    # review 1696 M4: the lab's west wall stands inside the floor part's edge: its own faces say where.
    face = lambda side, at, area: R.room_shell.Face("p", area, 0.0, 100.0, side, (0.0, 100.0), 0, False, (0, 1, 2), {0: [(at, 0.0, 0.0), (at, 100.0, 0.0), (at, 0.0, 100.0)]})
    faces = [face("W", 143.0, 5.0), face("W", 100.0, 1.0), face("E", 900.0, 1.0)]
    assert R.room_shell.plane(faces, "W", 0, 100.0) == 143.0
    assert R.room_shell.plane(faces, "N", 2, 100.0) == 100.0, "no face on that side: the floor's edge"


def test_a_picture_with_no_measured_rows_is_no_wall(monkeypatch):
    # review 1696 S1
    faces = [R.room_shell.Face(t, 1.0, 0.0, 1.0, "N", (0, 1), 0, False, (0, 1, 2), {}) for t in ("a", "b")]
    monkeypatch.setattr(R, "wall_rates", lambda f: ({}, {"a": [1.0]}))
    assert [f.picture for f in R.repeating(faces)] == ["a"]


def test_the_wall_is_the_picture_at_reds_height_not_the_larger_one(tmp_path, monkeypatch):
    # The Pewter Museum: the higher picture has more area; the one the hall shows at RED's height is the wall.
    wall, _ = measured(tmp_path, monkeypatch, [("wall1", shell(0.0, 1.4, 0)), ("wall2", shell(1.4, 3.2, 2))])
    assert wall == "lower"


def test_a_sealed_open_cell_beside_a_piece_is_not_in_its_box():
    # review-1700 W2: in every Center (1, 0) is open with no open cell beside it, under it a plant: it is wall, and the plant joins it to nothing.
    walked = {(x, y) for x in range(1, 6) for y in range(2, 4)}
    floor = R.floor_cells_of(walked | {(1, 0)}, {(1, 1)})
    assert (1, 0) not in floor and (1, 1) in floor, floor


def test_a_part_standing_on_a_picked_part_belongs_to_it_however_wide():
    """The lab's starter table: the top is as wide as the base and the ball stands sit on the top, neither under it in the part tree."""
    U = 100.0
    box = lambda x0, x1, y0, y1: ((x0 * U, x1 * U), (y0 * U, y1 * U), (x0 * 0, 1.0 * U))
    base = box(0.0, 3.0, 0.0, 0.3)
    others = {"top": box(0.0, 3.0, 0.25, 0.5), "stand": box(1.0, 1.3, 0.5, 0.6), "beside": box(3.5, 4.0, 0.25, 0.5), "high": box(1.0, 1.3, 1.6, 1.9)}
    assert sorted(R.own_room.riders(base, others, U)) == ["stand", "top"]


def test_a_lone_open_cell_beyond_a_side_does_not_bend_it():
    """Every Center has one open cell with no open cell beside it in the wall row ((1, 0)): the north wall is straight."""
    open_ = {(1, 0)} | {(x, z) for x in range(2, 9) for z in range(2, 8)}
    assert R.room_shell.straight_side(((0, 15), (1, 9)), "N", lambda x, z: (x, z) in open_)
    open_ |= {(2, 0)}
    assert not R.room_shell.straight_side(((0, 15), (1, 9)), "N", lambda x, z: (x, z) in open_)


def test_what_rides_on_a_made_counter_is_drawn_on_its_top():
    lay = lambda xs, zs: ((xs[0] / 100, xs[1] / 100), (zs[0] / 100, zs[1] / 100))
    lamps = [((420, 460, 220, 260), ["left"]), ((1020, 1060, 220, 260), ["right"])]
    surfaces = {(4, 2): 0.7, (10, 2): 0.7}
    got = R.own_room.on_surfaces(lamps, lay, surfaces)
    assert [(at, top, tris) for at, top, tris in got] == [((4.4, 2.4), 0.7, ["left"]), ((10.4, 2.4), 0.7, ["right"])]
    assert R.own_room.on_surfaces(lamps, lay, {(4, 2): 0.7}) is None, "one of them stands on nothing made"


def test_a_part_holding_things_apart_is_several_things_and_what_lies_on_one_is_of_it():
    """The Center's two glass tables are one part; its flowers and glass are parts of their own on them."""
    U = 100.0
    tables = [((0, 100, 0, 100), (0.0, 40.0), ["a"]), ((1000, 1100, 0, 100), (0.0, 40.0), ["b"]), ((30, 70, 30, 70), (40.0, 60.0), ["flower"]),
              ((0, 300, 0, 300), (0.0, 1.0), ["rug"])]
    got = R.own_room.things_apart(tables, U)
    assert sorted(sorted(t["tris"]) for t in got) == [["a", "flower"], ["b"], ["rug"]]


def test_one_parts_lumps_that_touch_are_one_thing_a_lamp_and_not_tins_or_stools():
    lamp = [((0, 20, 0, 20), (68.0, 110.0), ["post"]), ((2, 18, 2, 18), (110.0, 112.0), ["cap"]), ((5, 15, 5, 15), (112.0, 114.0), ["knob"])]
    tins = [((100 + 12 * n, 108 + 12 * n, 0, 8), (60.0, 70.0), [f"tin {n}"]) for n in range(3)]
    stools = [((300, 340, 0, 40), (0.0, 40.0), ["stool a"]), ((348, 388, 0, 40), (0.0, 40.0), ["stool b"])]
    got = R.own_room.hanging_together(lamp + tins + stools, 100.0)
    assert sorted(sorted(g[2]) for g in got) == [["cap", "knob", "post"], ["stool a"], ["stool b"], ["tin 0"], ["tin 1"], ["tin 2"]]
    assert R.own_room.hanging_together([((0, 10, 0, 10), (0.0, 30.0), ["a"]), ((0, 10, 0, 10), (40.0, 41.0), ["b"])], 100.0)[0][2] == ["a"], "one above another, not touching"


def test_a_taken_table_keeps_the_top_that_is_another_parts():
    U = 100.0
    legs = {"model": (0, 100, 0, 100), "y": (0.0, 40.0), "tris": ["legs"], "parts": [1]}
    top = {"model": (0, 100, 0, 100), "y": (40.0, 45.0), "tris": ["top"], "parts": [2]}
    rug = {"model": (0, 100, 0, 100), "y": (0.0, 1.0), "tris": ["rug"], "parts": [3]}
    tin = {"model": (300, 310, 0, 10), "y": (40.0, 45.0), "tris": ["tin"], "parts": [4]}
    got, also = R.own_room.with_flats([legs, top, rug, tin], 0, U, set())
    assert got["tris"] == ["legs", "top"] and got["parts"] == [1, 2] and also == [1]
    assert R.own_room.with_flats([legs, top], 0, U, {1})[1] == [], "what is drawn already is not drawn twice"


def test_a_chairs_wheels_and_back_are_its_seats_and_two_chairs_are_two():
    U = 100.0
    def chair(x, name):
        seat = ((x, x + 60, 0, 60), (40.0, 48.0), [name + " seat"])
        back = ((x + 5, x + 55, 50, 62), (48.0, 90.0), [name + " back"])
        wheels = [((x + dx, x + dx + 8, dz, dz + 8), (0.0, 6.0), [name + " wheel"]) for dx in (4, 48) for dz in (4, 48)]
        return [seat, back] + wheels
    rug = ((-100, 400, -100, 200), (0.0, 1.0), ["rug"])
    got = R.own_room.belonging(chair(0, "a") + chair(200, "b") + [rug], U)
    assert sorted(sorted(set(g[2])) for g in got) == [["a back", "a seat", "a wheel"], ["b back", "b seat", "b wheel"], ["rug"]]


def test_a_thing_far_from_any_blocked_cell_goes_as_far_as_it_must():
    blocked = lambda x, z: x == 0
    box = ((3.2, 3.8), (2.2, 2.8))
    assert R.own_room.slide_to_blocked(box, blocked, set()) is None
    dx, dz = R.own_room.slide_to_blocked(box, blocked, set(), reach=4)
    assert 0.0 <= 3.2 + dx and 3.8 + dx <= 1.0


def test_a_statues_creature_rides_its_pillar_though_it_sticks_out_past_it():
    U = 100.0
    pillar = ((1122, 1228), (0, 153), (116, 216))
    creature = ((1125, 1224), (149, 273), (94, 236))
    shelf_above = ((1122, 1228), (220, 240), (116, 216))
    wide_top = ((1000, 1360), (153, 160), (116, 216))
    assert R.own_room.riders(pillar, {"creature": creature, "shelf": shelf_above, "top": wide_top}, U) == ["creature"]


def test_a_standing_thing_on_walked_cells_slides_to_blocked_empty_cells_within_one():
    blocked = lambda x, z: x <= 0
    assert R.own_room.slide_to_blocked(((1.0, 2.0), (3.0, 4.0)), blocked, set()) == (-1.0, 0.0)
    assert R.own_room.slide_to_blocked(((1.0, 2.0), (3.0, 4.0)), blocked, {(0, 3), (0, 2), (0, 4)}) is None
    assert R.own_room.slide_to_blocked(((3.0, 4.0), (3.0, 4.0)), blocked, set()) is None, "more than a cell away: not drawn"


def test_firereds_seat_takes_lets_gos_seat_on_or_beside_its_cell():
    things = [{"words": {"chair"}, "box": (((11.2, 12.0), (5.1, 5.9)))}, {"words": {"chair"}, "box": ((12.1, 12.9), (5.1, 5.9))},
              {"words": {"sofa"}, "box": ((0.0, 1.0), (5.0, 7.0))}]
    assert R.own_room.takes([[(11, 5)], [(12, 5)]], things, {"chair", "stool"}) == [0, 1]
    assert R.own_room.takes([[(11, 5)], [(20, 5)]], things, {"chair"}) == [0, 0], "a run with none gets a copy of one taken"
    assert R.own_room.takes([[(20, 5)]], things, {"chair"}) is None, "no seat anywhere near: the kind keeps what it had"


class Named(Made):
    key = "r000/made"

    def name(self, i):
        return self.parts[i][0]


def test_the_importer_takes_slides_lays_or_names_what_stands_on_walked_cells(monkeypatch):
    def block(x, z, high):
        x0, x1, z0, z1 = x * U + 5, x * U + 85, z * U + 5, z * U + 85
        return [(0, [(x0 / U, 0.0, z0 / U), (x1 / U, 0.0, z0 / U), (x1 / U, high, z1 / U), (x0 / U, high, z1 / U)])]
    mdl = Named([("chair01", block(6, 5, 0.8)), ("easel01", block(1, 3, 0.8)), ("paper01", block(4, 4, 0.0)), ("table09", block(4, 6, 0.8))])
    monkeypatch.setattr(R, "UNIT", U)
    monkeypatch.setattr(R, "material_words", lambda m, i, t: {m.name(i).rstrip("0123456789")})
    outline = lambda xs, zs: ((xs[0] / U, xs[1] / U), (zs[0] / U, zs[1] / U))
    walkable = {(x, z) for x in range(1, 8) for z in range(2, 8)}      # column 0 is wall
    extras, dropped = [], []
    got = R.walked_things(mdl, [(i, None) for i in range(4)], outline, ((0, 8), (2, 8)), walkable, set(), {"walked blue stool": [[(5, 5)]]},
                          lambda tris, suffix, centre: suffix, extras, dropped)
    at = {e["source"].split(":")[1]: e["at"] for e in extras}
    assert got == ["walked blue stool"] and at["chair01"] == [5.5, 5.5], at
    assert at["easel01"][0] < 1.0, "slid to the wall"
    assert at["paper01"] == [4.45, 4.45] and not dropped, (at, dropped)
    assert at["table09"][0] < 1.0, "a table far from the wall goes to it, however many cells (R15)"


def test_a_seat_taken_is_no_wider_than_its_run_and_says_how_high_one_sits(monkeypatch):
    """The joined head's review, small 1 and 2: a two-cell sofa copied to a run of one cell is shrunk into it (never over a walked cell), and the
    seat taken keeps the height one sits at, or RED walks through it."""
    U = 100.0
    def top(x0, x1, z0, z1, high):
        a, b, c, d = x0 * U, x1 * U, z0 * U, z1 * U
        return [(0, (0, 1, 2), {0: [(a, high, c), (b, high, c), (b, high, d)]}, None), (0, (0, 1, 2), {0: [(a, high, c), (b, high, d), (a, high, d)]}, None)]
    class Sofa(Named):
        def triangles(self, bones):
            return top(3.0, 5.0, 5.0, 6.0, 0.4 * U)
    mdl = Sofa([("sofa01", [])])
    monkeypatch.setattr(R, "UNIT", U)
    monkeypatch.setattr(R, "material_words", lambda m, i, t: {"sofa"})
    extras, heights = [], {}
    got = R.walked_things(mdl, [(0, None)], lambda xs, zs: ((xs[0] / U, xs[1] / U), (zs[0] / U, zs[1] / U)), ((0, 8), (2, 8)), set(), set(),
                          {"walked sofa": [[(3, 5)]]}, lambda tris, suffix, centre: suffix, extras, [], heights=heights)
    assert got == ["walked sofa"] and extras[0]["scale"] == 0.5, extras
    assert heights == {"walked sofa": 0.2}, heights


def test_what_hangs_by_a_wall_is_drawn_though_its_box_reaches_over_a_walked_cell(monkeypatch):
    """rooms-lacks, posters and frames: thin, upright and off the floor beside a wall, it hangs there (D-1403 (c)), whatever side the shell knows
    of it. The same in the middle of the floor, or a cup on a table, hangs on nothing."""
    U = 100.0
    def board(x0, x1, z0, z1, y0, y1):
        v = [(x0 * U, y0 * U, z0 * U), (x1 * U, y0 * U, z1 * U), (x1 * U, y1 * U, z1 * U), (x0 * U, y1 * U, z0 * U)]
        return [(0, (0, 1, 2), {0: [v[0], v[1], v[2]]}, None), (0, (0, 1, 2), {0: [v[0], v[2], v[3]]}, None)]
    at = [(3.2, 3.8, 2.9, 3.05, 0.9, 1.7),      # on the wall north of row 3, its box over the walked cell
          (3.2, 3.8, 5.4, 5.55, 0.9, 1.7),      # mid-floor
          (5.2, 5.35, 3.0, 3.15, 0.8, 0.95)]    # a cup
    class Boards(Named):
        def triangles(self, bones):
            return [t for b in bones for t in board(*at[b])]
    mdl = Boards([("poster01", []), ("poster02", []), ("cup01", [])])
    monkeypatch.setattr(R, "UNIT", U)
    monkeypatch.setattr(R, "material_words", lambda m, i, t: {"poster"})
    extras, dropped = [], []
    walkable = {(x, z) for x in range(1, 8) for z in range(3, 8)}
    R.walked_things(mdl, [(0, None), (1, None), (2, None)], lambda xs, zs: ((xs[0] / U, xs[1] / U), (zs[0] / U, zs[1] / U)), ((0, 8), (2, 8)), walkable, {(x, 2) for x in range(8)}, {},
                    lambda tris, suffix, centre: suffix, extras, dropped)
    assert [(e["source"].split(":")[1], e["at"]) for e in extras] == [("poster01", [3.5, 2.975])], (extras, dropped)


def test_a_heap_no_cell_takes_is_placed_part_by_part(monkeypatch):
    U = 100.0
    def quad(x0, x1, z0, z1, y0, y1):
        v = [(x0, y0, z0), (x1, y0, z0), (x1, y1, z1), (x0, y1, z1)]
        return [(0, (0, 1, 2), {0: [v[0], v[1], v[2]]}, None), (0, (0, 1, 2), {0: [v[0], v[2], v[3]]}, None)]
    at = {0: (110, 760, 210, 260), 1: (110, 160, 250, 700)}      # two long parts that touch in a corner: together no blocked cells take them
    class Two(Named):
        def triangles(self, bones):
            return [t for b in bones for t in quad(*at[b], 0.0, 80.0)]
    mdl = Two([("rail01", []), ("rail02", [])])
    monkeypatch.setattr(R, "UNIT", U)
    monkeypatch.setattr(R, "material_words", lambda m, i, t: {"rail"})
    walkable = {(x, z) for x in range(1, 8) for z in range(3, 8)}      # row 2 and column 0 are wall
    extras, dropped = [], []
    R.walked_things(mdl, [(0, None), (1, None)], lambda xs, zs: ((xs[0] / U, xs[1] / U), (zs[0] / U, zs[1] / U)), ((0, 8), (2, 8)), walkable, set(), {},
                    lambda tris, suffix, centre: suffix, extras, dropped)
    assert sorted(e["source"].split(":")[1] for e in extras) == ["rail01", "rail02"] and not dropped, (extras, dropped)


def test_a_thing_that_would_shrink_below_half_is_no_seat_or_table_to_take(monkeypatch):
    """The Pokemon Centers (12-22): a lump of the room's own walls and seats was taken as FireRed's table and drawn at 3 to 24 hundredths, a speck, and the
    table was gone."""
    U = 100.0
    def top(x0, x1, z0, z1, high):
        a, b, c, d = x0 * U, x1 * U, z0 * U, z1 * U
        return [(0, (0, 1, 2), {0: [(a, high, c), (b, high, c), (b, high, d)]}, None), (0, (0, 1, 2), {0: [(a, high, c), (b, high, d), (a, high, d)]}, None)]
    class Room(Named):
        def triangles(self, bones):
            return top(0.0, 14.0, 2.0, 8.0, 0.4 * U)
    mdl = Room([("table01", [])])
    monkeypatch.setattr(R, "UNIT", U)
    monkeypatch.setattr(R, "material_words", lambda m, i, t: {"table"})
    extras = []
    got = R.walked_things(mdl, [(0, None)], lambda xs, zs: ((xs[0] / U, xs[1] / U), (zs[0] / U, zs[1] / U)), ((0, 16), (2, 8)), set(), set(),
                          {"table": [[(11, 6), (12, 6), (11, 7), (12, 7)]]}, lambda tris, suffix, centre: suffix, extras, [])
    assert got == [], got
    assert not [e for e in extras if e["scale"] < 0.5], extras


def test_a_wall_thing_the_rooms_own_side_shows_is_accounted_for():
    plan = [dict(kind='window', cells=[[3, 0]]), dict(kind='table', cells=[[1, 1]]), dict(kind='poster', cells=[[2, 0]])]
    entry = dict(pieces={'table': {}}, shell_shows=['window'])
    assert R.unaccounted(plan, entry) == [('poster', [[2, 0]])]


def test_the_row_of_the_lump_names_every_room_it_stood_in():
    """41 rooms drew a lump of their own walls as a speck (read in the made rooms, 12-22): every Pokemon Center FireRed's plans have, and three more.
    A player's update makes each again."""
    here = os.path.dirname(os.path.abspath(__file__))
    with open(os.path.join(here, "..", "..", "room-plans.json"), encoding="utf-8") as f:
        plans = json.load(f)["rooms"]
    with open(os.path.join(here, "..", "..", "..", "installer", "recipes", "letsgo_rooms", "a-lump-of-the-room-is-no-table.json"), encoding="utf-8") as f:
        areas = set(json.load(f)["areas"])
    centers = {r for r in plans if "PokemonCenter" in r}
    assert len(centers) == 38 and areas == centers | {"CeladonCity_Hotel", "FuchsiaCity_WardensHouse", "PokemonMansion_2F"}
    takes = lambda k: k.startswith("walked ") or k in ("table", "plant")
    assert all(any(takes(p["kind"]) for p in plans[r]) for r in areas), "only a room with a seat, table or plant could have had one taken"


def test_a_sheet_in_the_air_is_not_left_floating_over_walked_floor(monkeypatch):
    """The Safari Zone's rest houses (12-22): a counter's flat top and its glass stayed where Let's Go has them, half a cell up, over floor RED walks on,
    with no counter under them. Only what lies on the floor lies where it is."""
    U = 100.0
    def sheet(x, z, high):
        a, b, c, d = x * U + 5, x * U + 95, z * U + 5, z * U + 95
        y = R.FLOOR_Y + high * U
        return [(0, (0, 1, 2), {0: [(a, y, c), (b, y, c), (b, y, d)]}, None), (0, (0, 1, 2), {0: [(a, y, c), (b, y, d), (a, y, d)]}, None)]
    class Sheets(Named):
        def triangles(self, bones):
            return [t for i in bones for t in self.parts[i][1]]
        def lumps(self, i):
            return [(None, self.parts[i][1])]
    mdl = Sheets([("glass01", sheet(3, 3, 0.6)), ("mat01", sheet(5, 5, 0.0))])
    monkeypatch.setattr(R, "UNIT", U)
    monkeypatch.setattr(R, "material_words", lambda m, i, t: {m.name(i).rstrip("0123456789")})
    walkable = {(x, z) for x in range(8) for z in range(2, 8)}
    extras, dropped = [], []
    R.walked_things(mdl, [(0, None), (1, None)], lambda xs, zs: ((xs[0] / U, xs[1] / U), (zs[0] / U, zs[1] / U)), ((0, 8), (2, 8)), walkable, set(), {},
                    lambda tris, suffix, centre: suffix, extras, dropped)
    assert [e["source"].split(":")[1] for e in extras] == ["mat01"] and dropped == ["r000/made:glass01"], (extras, dropped)


def test_what_stands_wholly_beyond_the_walls_is_not_made(monkeypatch):
    """24 rooms (12-22): Let's Go's surroundings stood up to 30 cells outside FireRed's room, seen over its walls or costing loading only."""
    boxes = {"in": ((-0.5, 0, -0.5), (0.5, 1, 0.5)), "wide": ((-20, 0, -15), (20, 1, 15))}
    def extra(name, at, path="in", scale=1.0):
        return {"path": path, "at": at, "scale": scale, "source": name}
    extras = [extra("on the floor", [3, 3]), extra("on the wall's edge", [10.6, 3]), extra("east", [12, 3]), extra("north", [3, -30]),
              extra("west", [-1.8, 3]), extra("south", [3, 9.8]), extra("a backdrop round the room", [5, 4], "wide"), extra("small far off", [-10, 3], "wide", 0.1)]
    kept, gone = R.beyond_the_walls(extras, (10, 8), boxes.__getitem__)
    assert [e["source"] for e in kept] == ["on the floor", "on the wall's edge", "a backdrop round the room"], kept
    assert [e["source"] for e in gone] == ["east", "north", "west", "south", "small far off"], gone


def test_nothing_of_lets_gos_stands_in_reds_way():
    """12 readings (12-22): counters, drums, shelves and machines of Let's Go's stood on floor FireRed walks on, and RED walked through them."""
    def box(x0, x1, z0, z1, low, high, mat="drumcan01"):
        top = [((x0, high, z0), (x1, high, z0), (x1, high, z1)), ((x0, high, z0), (x1, high, z1), (x0, high, z1))]
        side = [((x0, low, z0), (x1, low, z0), (x1, high, z0)), ((x0, low, z0), (x1, high, z0), (x0, high, z0))]
        return [(mat, t) for t in top + side]
    walkable = {(x, z) for x in range(1, 8) for z in range(2, 8)}
    stands = R.own_room.in_the_way
    assert stands(box(3, 4, 3, 4, 0, 0.8), walkable, set()), "a drum on a walked cell"
    assert not stands(box(0, 1, 3, 4, 0, 0.8), walkable, set()), "on the wall"
    assert not stands(box(3, 4, 3, 4, 0, 0.8), walkable, {(3, 3)}), "on a seat of the plan RED sits on"
    assert not stands(box(3, 4, 3, 4, 0, 0.05), walkable, set()), "a mat"
    assert not stands(box(3, 4, 3, 4, 0.8, 0.82), walkable, set()), "over his head's height: not in his way"
    assert not stands(box(3, 3.15, 1, 6, 0, 0.9), walkable, set()), "a thin rail or screen keeps its place"
    assert not stands(box(2, 5, 3, 6, 0, 0.8, "stairs01_step"), walkable, set()), "steps are walked"
    assert not stands(box(0.1, 1.2, 3, 4, 0, 0.8), walkable, set()), "an edge over a walked cell is not in the way"


def test_what_lay_on_a_thing_that_is_not_drawn_goes_with_it():
    def sheet(x0, x1, z0, z1, y):
        return [("top", ((x0, y, z0), (x1, y, z0), (x1, y, z1))), ("top", ((x0, y, z0), (x1, y, z1), (x0, y, z1)))]
    gone = [((3.0, 4.0, 3.0, 4.0), 0.0, None)]
    assert R.own_room.lay_on(sheet(3.1, 3.9, 3.1, 3.9, 0.8), gone), "a counter's top over a counter that is gone"
    assert not R.own_room.lay_on(sheet(3.1, 3.9, 3.1, 3.9, 0.8), gone + [((3.0, 4.0, 3.0, 4.0), 0.0, (0, 0))]), "it lies on one that is drawn"
    assert not R.own_room.lay_on(sheet(5.0, 6.0, 3.0, 4.0, 0.8), gone), "beside it"
    assert not R.own_room.lay_on(sheet(3.1, 3.9, 3.1, 3.9, 0.0), gone), "a mat on the floor stays"
    assert not R.own_room.lay_on(sheet(3.1, 3.9, 3.1, 3.9, 0.8) + [("top", ((3.1, 0.0, 3.1), (3.9, 0.0, 3.1), (3.9, 0.8, 3.1)))], gone), "a standing thing is no sheet"
