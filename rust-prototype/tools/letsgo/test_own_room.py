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
