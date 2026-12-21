"""loose-room-pieces (1.3.1): an open-backed piece stands only with its back to a wall. Where a room stands a machine or computer with no wall behind it (the plan's
`against_wall` unset), the pick takes a machine that is closed at the back (the nearest in size of the first place that has one), and only when none anywhere fits an open one.
No panel is made up: the piece is whole as Let's Go drew it. Made-up triangles; no game files."""
import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as R  # noqa: E402
import room_cover  # noqa: E402


def quad(a, b, c, d):
    return [(a, b, c), (a, c, d)]


def box(back=True, front=True, z0=0.0, z1=0.4, x1=1.0, y1=1.0):
    """A box 1 wide, `y1` high, from z0 to z1, facing +z: a front face (+z), a top, and a back face (-z) only when `back`."""
    t = []
    if front:
        t += quad((0, 0, z1), (x1, 0, z1), (x1, y1, z1), (0, y1, z1))
    t += quad((0, y1, z1), (x1, y1, z1), (x1, y1, z0), (0, y1, z0))
    if back:
        t += quad((x1, 0, z0), (0, 0, z0), (0, y1, z0), (x1, y1, z0))
    return t


class Cols(dict):
    def moved(self, pos):
        return Cols({0: pos})


class Model:
    """What open_back_of reads of a model: `triangles(bones)` as (material, (a, b, c), columns, normals), positions in Let's Go units (100 to a cell)."""
    def __init__(self, tris, units=R.UNIT):
        pos, self.tris = [], []
        for t in tris:
            ix = []
            for v in t:
                pos.append(tuple(x * units for x in v))
                ix.append(len(pos) - 1)
            self.tris.append((0, tuple(ix), None, None))
        self.cols = Cols({0: pos})

    def triangles(self, bones):
        return [(m, f, self.cols, nr) for m, f, _, nr in self.tris]


def extent(m):
    pts = m.cols[0]
    return [(min(p[i] for p in pts), max(p[i] for p in pts)) for i in range(3)]


def test_a_box_with_no_back_is_open_backed_and_one_with_a_back_is_not():
    assert room_cover.open_backed(box(back=False)) is True
    assert room_cover.open_backed(box(back=True)) is False


def test_a_candidate_is_judged_in_the_orientation_the_room_lays_it():
    open_at_back = Model(box(back=False))
    assert R.open_back_of(open_at_back, 0, None, 0, extent(open_at_back)) is True
    closed = Model(box(back=True))
    assert R.open_back_of(closed, 0, None, 0, extent(closed)) is False
    # the same open box laid one quarter turn off (its front looks along +x, so its back plane is x = 0): made turned the right quarter it is open at the back again,
    # and turned the other way (the back at the front's side) it reads closed: the turn is part of the judgement
    sideways = Model([tuple((z, y, -x) for (x, y, z) in t) for t in box(back=False)])      # turned a quarter: its front looks along +x
    e = extent(sideways)
    verdicts = {q: R.open_back_of(sideways, 0, None, q, e) for q in range(4)}
    assert verdicts[1] is True, "turned so that its front looks along +z: its back is open"
    assert verdicts[3] is False, "turned so that its front is at the back plane: that plane is covered"


def test_the_room_s_plan_says_when_a_piece_stands_free():
    plan = [dict(kind="computer", against_wall=True), dict(kind="computer"), dict(kind="plant")]
    assert R.free_standing_kind(plan, "computer") is True
    assert R.free_standing_kind(plan, "plant") is True
    assert R.free_standing_kind(plan, "machine") is False
    assert R.free_standing_kind([dict(kind="computer", against_wall=True)], "computer") is False


def test_the_kinds_are_the_machines_and_computers_and_the_selection_demotes_an_open_back_where_the_room_stands_one_free():
    assert {"machine", "computer"} <= set(R.OPEN_BACK_KINDS)
    src = open(os.path.join(HERE, "import_letsgo_rooms.py"), encoding="utf-8").read()
    assert "closed_wanted and not kit_part and not pick and open_back_of(" in src, "the candidate loop must refuse an open back (to the fallback) where the room stands the kind free"
    assert "not frozen(name) and free_standing_kind(plans[name], kind)" in src, "a released room keeps its pieces as shipped (RC-24)"
