"""museum-beige-block (BUG-3ae8fec8): FireRed closes a stairwell's end with a panel on its own cells. It is the end panel of that stairwell's own railing: its
picture and height. A made-up stairwell: steps under the floor, a railing along one long side (a post at each end, a bar) and along one short side."""
import tempfile
import os

import import_letsgo_rooms as R
import room_cover


def made_stairwell(path):
    post = lambda x, z: ((x - 0.12, 0.0, z - 0.12), (x + 0.12, 1.1, z + 0.12))
    R._made_parts(path, [("stair01_steps", (0.6, 0.6, 0.6, 1.0), [((-0.8, -1.8, -1.9), (1.0, 0.0, 1.9))]),
                         ("stair02_rail", (0.3, 0.2, 0.15, 1.0), [post(-0.9, -1.0), post(-0.9, 1.8), post(0.9, -1.0),
                                                                  ((-0.96, 0.9, -1.0), (-0.84, 1.0, 1.8)), ((-0.9, 0.9, -1.06), (0.9, 1.0, -0.94))])])


def test_the_panel_is_the_railings_long_run_at_the_cells_depth():
    d = tempfile.mkdtemp()
    src, dst = os.path.join(d, "stairs.glb"), os.path.join(d, "panel.glb")
    made_stairwell(src)
    size = room_cover.rail_end(src, dst, (0.92, 1.92))
    assert size is not None
    w, h, depth = size
    assert abs(depth - 1.92) < 0.02 and abs(h - 1.1) < 0.02 and w < 0.3, size
    prims = room_cover._glb_prims(dst)[2]
    assert {p[1] for p in prims} == {"stair02_rail"}, "the railing's own picture and nothing else"
    spans = [(min(v[2] for v in t), max(v[2] for v in t)) for p in prims for t in p[4] if min(v[1] for v in t) > 0.85]
    for z in (-0.9, -0.5, 0.0, 0.5, 0.9):
        assert any(a - 0.01 <= z <= b + 0.01 for a, b in spans), ("the top rail stops", z)


def test_a_stairwell_with_no_railing_gives_no_panel():
    d = tempfile.mkdtemp()
    src = os.path.join(d, "stairs.glb")
    R._made_parts(src, [("steps", (0.6, 0.6, 0.6, 1.0), [((-1.0, -1.8, -1.9), (1.0, 0.0, 1.9))])])
    assert room_cover.rail_end(src, os.path.join(d, "panel.glb"), (0.92, 1.92)) is None


def test_the_rooms_panel_takes_the_railing_of_its_own_stairwell():
    d = tempfile.mkdtemp()
    made_stairwell(os.path.join(d, "s.glb"))
    R.stair_panel_piece(os.path.join(d, "p.glb"), 1.0, 2.0)
    entry = {"pieces": {"stairs down": {"path": "letsgo/rooms/s.glb"}, "stair panel": {"path": "letsgo/rooms/p.glb", "want": [0.92, 1.92]}}}
    assert R.stair_panels("MadeUp_Museum", entry, d, lambda *_: None)
    assert abs(entry["pieces"]["stair panel"]["size"][1] - 1.1) < 0.02
    assert {p[1] for p in room_cover._glb_prims(os.path.join(d, "p.glb"))[2]} == {"stair02_rail"}


def test_a_stair_panel_is_made_by_rule():
    assert R.made_how_for("stair panel") == "stair_panel"
