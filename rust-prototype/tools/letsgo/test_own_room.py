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
    return (mi, [(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)])


def storeys():
    """The lab: a wainscot 0..0.83, the wall over it 0.81..2.96 and the gallery's wall 3.3..7.0, on the three sides one sees."""
    faces = []
    for y0, y1, mi in ((0.0, 0.83, 1), (0.81, 2.96, 0), (3.3, 7.0, 2)):
        faces += [upright(0.0, 10.0, y0, y1, 0.0, mi)] + [(mi, [(x, y0, 0.0), (x, y0, 11.0), (x, y1, 11.0), (x, y1, 0.0)]) for x in (0.0, 10.0)]
    return Made([("floor01", [flat(0.0, 10.0, 0.0, 11.0)]), ("wall", faces)], ("lower", "frame", "upper"))


def test_the_wall_is_measured_on_the_storey_one_stands_in(tmp_path, monkeypatch):
    for n in ("lower", "frame", "upper"):
        (tmp_path / (n + ".png")).write_bytes(b"")
    monkeypatch.setattr(R.gf2glb, "choose", lambda shader, mat, m, a, b: (shader, None))
    monkeypatch.setattr(R.gf2glb, "tex_name", lambda m, mat, shader: shader)
    monkeypatch.setattr(R, "see_through", lambda mat, model=None, texdir=None: False)
    lab = storeys()
    assert R.wall_texture(lab, str(tmp_path))[0] == "lower", "not the gallery's, though it is higher and larger"
    trim = R.wall_trim(lab, str(tmp_path))
    assert [(t["texture"], t["band"], t["post"]) for t in trim] == [("frame", [0.0, 0.83], 0)]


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
