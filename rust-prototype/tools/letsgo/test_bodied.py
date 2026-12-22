"""A machine or a stove is a whole piece with a body, or it is made (BUG-c0f42b3f: a stack of rings, loose panels; BUG-76f6efa9: hob plates with nothing under them)."""
import room_cover
import import_letsgo_rooms as rooms


def box(x0, y0, z0, x1, y1, z1):
    c = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
    quads = ((0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3))
    return [(c[a], c[b], c[d]) for a, b, _, d in quads] + [(c[b], c[e], c[d]) for _, b, e, d in quads]


def test_a_whole_machine_has_a_body():
    assert room_cover.has_body(box(-1, 0, -0.5, 1, 1, 0.5))


def test_a_stack_of_rings_has_none():
    rings = [t for i in range(5) for t in box(-0.5, i * 0.4, -0.5, 0.5, i * 0.4 + 0.08, 0.5)]
    assert not room_cover.has_body(rings)


def test_a_hob_on_legs_at_one_end_has_none():
    stove = box(-1, 0.8, -0.5, 1, 0.9, 0.5) + box(0.8, 0, -0.5, 1, 0.8, -0.4) + box(0.8, 0, 0.4, 1, 0.8, 0.5)
    assert not room_cover.has_body(stove)


def test_only_machines_and_stoves_are_asked_for_one_and_a_stove_without_is_made_a_stove():
    assert rooms.BODIED_KINDS == ("machine", "kitchen")
    assert rooms.made_how_for("kitchen") == "stove" and "stove" in rooms.MAKERS


def test_the_made_stove_has_a_body(tmp_path):
    out = str(tmp_path / "stove.glb")
    rooms.MAKERS["stove"](out, 2.0, 1.0)
    assert room_cover.has_body([t for p in room_cover._glb_prims(out)[2] for t in p[4]])
