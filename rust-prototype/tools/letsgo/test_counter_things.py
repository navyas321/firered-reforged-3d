"""The till, the counter's standing signs and the clerk's back desk (owner's photo of Let's Go's Mart, 12-22): laid by Let's Go's counter onto
FireRed's counter cells and the blocked cells behind it, on a made-up Mart."""
import os

import import_letsgo_rooms as R  # noqa: E402

U = 100.0


class Mart:
    """Each part a box in cells: (name, (x0, x1, y0, y1, z0, z1))."""
    meshes = {}

    def __init__(self, parts):
        self.parts, self.key, self.box = parts, "made/up", None
        self.m = {"bones": [{"name": n, "parent": -1} for n, _ in parts], "materials": [{"name": "paint", "shader": "s"}]}

    def name(self, i):
        return self.parts[i][0]

    def under(self, i):
        return [i]

    def triangles(self, bones, drop=()):
        out = []
        for b in bones:
            x0, x1, y0, y1, z0, z1 = (v * U for v in self.parts[b][1])
            v = [(x0, y0, z0), (x1, y0, z0), (x1, y1, z1), (x0, y1, z1)]
            out += [(0, f, {0: v}, None) for f in ((0, 1, 2), (0, 2, 3))]
        return out

    def extent(self, bones):
        pts = [t[2][0][v] for t in self.triangles(bones) for v in t[1]]
        return tuple((min(p[i] for p in pts), max(p[i] for p in pts)) for i in range(3)) if pts else None

    def surface(self, word):
        return None


PARTS = [("floor01", (0, 11, -0.01, 0, 0, 9)),
         ("counter_01", (4, 4.8, 0, 0.65, 1, 3.8)), ("showcase_01", (1, 4, 0, 0.65, 3, 3.8)),
         ("machine05_01", (4.16, 4.74, 0.65, 1.07, 1.36, 1.95)), ("pamphlet_set01", (1.8, 2.4, 0.65, 1.14, 3.1, 3.4)),
         ("objset06", (2.2, 4.0, 0, 1.0, 1.0, 1.6)), ("book03_01", (2.3, 2.9, 1.0, 1.3, 1.04, 1.33))]
COUNTER = [[3, 2], [3, 3], [3, 4], [0, 4], [1, 4], [2, 4]]
BEHIND = {(0, 1), (1, 1), (0, 2), (0, 3)}


def laid(tmp_path, monkeypatch, name="MadeUp_Mart"):
    wrote = {}
    monkeypatch.setattr(R, "write_piece", lambda mdl, texdir, tris, out, centre: wrote.setdefault(os.path.basename(out), (tris, centre)))
    monkeypatch.setattr(R, "wall_faces", lambda *a: [])
    monkeypatch.setattr(R, "material_words", lambda mdl, i, words: set(words))
    plan = [{"kind": "counter", "cells": COUNTER, "size": [1, 3], "side": "south"}]
    walkable = {(x, z) for x in range(11) for z in range(1, 9)} - BEHIND - {tuple(c) for c in COUNTER}
    _, extras = R.shell_and_extras(Mart(PARTS), str(tmp_path), name, plan, {"counter": {"class": "piece"}}, ((0, 11), (0, 9)), walkable,
                                   {(4, 8)}, {1, 2}, {}, str(tmp_path), "made_up")
    return {e["source"].split(":")[1]: (e, wrote[os.path.basename(e["path"])]) for e in extras}, walkable


def cell(e):
    return (int(e["at"][0]), int(e["at"][1]))


def test_the_till_and_the_signs_stand_on_firereds_counter(tmp_path, monkeypatch):
    got, _ = laid(tmp_path, monkeypatch)
    till, sign = got["machine05_01"], got["pamphlet_set01"]
    assert cell(till[0]) == (3, 2), till[0]      # FireRed's own drawn till
    assert cell(sign[0]) == (1, 4), sign[0]      # FireRed's own drawn paper
    for e, (tris, centre) in (till, sign):
        assert min(t[2][0][v][1] for t in tris for v in t[1]) == 0.65 * U and centre[1] == R.FLOOR_Y      # on the top, not on the floor


def test_the_back_desk_stands_with_its_binders_on_blocked_cells_behind_the_counter(tmp_path, monkeypatch):
    got, walkable = laid(tmp_path, monkeypatch)
    (name,) = [k for k in got if "objset06" in k]
    e, _ = got[name]
    assert "book03_01" in name, name
    wide = 1.8 * e["scale"]
    covered = {(x, int(e["at"][1])) for x in range(int(e["at"][0] - wide / 2 + 1e-6), int(e["at"][0] + wide / 2 - 1e-6) + 1)}
    assert covered <= BEHIND and not covered & walkable, (e, covered)
