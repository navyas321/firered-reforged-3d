"""Design own rooms, T1 and T2: the floor one walks, and the wall of the storey one stands in. Made-up models with the lab's and the Center's
names and boxes; no game file."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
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
    assert not R.room_shell.straight_side(box, "W", lambda x, z: (x, z) == (-1, 4))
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


def test_a_sealed_open_cell_beside_a_piece_is_not_in_its_box():
    # review-1700 W2: in every Center (1, 0) is open with no open cell beside it, under it a plant: it is wall, and the plant joins it to nothing.
    walked = {(x, y) for x in range(1, 6) for y in range(2, 4)}
    floor = R.floor_cells_of(walked | {(1, 0)}, {(1, 1)})
    assert (1, 0) not in floor and (1, 1) in floor, floor
