"""ROOM-PIECES-1221 K3 and K4: a thing on a wall is flat; a pane has its own picture and a window its frame. Made-up models of boxes, no game files.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_room_wall_things.py"""
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as R  # noqa: E402

BOX = ((0.0, 2000.0), (0.0, 2000.0))      # the room's box (x, z); a part against its low-z wall faces south (+z)


def box_tris(mat, x0, x1, y0, y1, z0, z1):
    c = [(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0), (x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]
    quads = [(0, 1, 2, 3), (5, 4, 7, 6), (4, 0, 3, 7), (1, 5, 6, 2), (3, 2, 6, 7), (4, 5, 1, 0)]
    cols = {0: c}
    out = []
    for a, b, d, f in quads:
        out.append((mat, (a, b, d), cols, [(0.0, 0.0, 1.0)] * 8))
        out.append((mat, (a, d, f), cols, [(0.0, 0.0, 1.0)] * 8))
    return out


def model(parts, mats, folder="r025pc01"):
    """parts: [(name, parent index (0 is the root), triangles)]; mats: [material names]."""
    with tempfile.TemporaryDirectory() as romfs:
        os.makedirs(os.path.join(romfs, "bin", "field", "model", folder))
        open(os.path.join(romfs, "bin", "field", "model", folder, folder + "_00.gfbmdl"), "wb").close()
        real = R.gfbmdl.load
        bones = [{"name": "root", "parent": -1}] + [{"name": n, "parent": p} for n, p, _ in parts]
        R.gfbmdl.load = lambda data: {"bones": bones, "groups": [], "meshes": [], "materials": [{"name": m, "shader": ""} for m in mats]}
        try:
            mdl = R.Model(romfs, folder + "/" + folder + "_00")
        finally:
            R.gfbmdl.load = real
    own = {i + 1: t for i, (_, _, t) in enumerate(parts)}
    parent = {i + 1: p for i, (_, p, _) in enumerate(parts)}

    def triangles(bs, drop=()):
        out = []
        for b in bs:
            if b in mdl.objects:
                out += mdl.objects[b][1]
                continue
            out += own.get(b, [])
            out += [t for k in own if parent[k] == b for t in own[k]]
        return out
    mdl.triangles = triangles
    mdl.under = lambda i: [i] + [k for k in own if parent[k] == i]
    return mdl


def test_a_thing_on_a_wall_is_no_deeper_than_half_a_cell():
    car = model([("elevator_car", 0, box_tris(0, 0.0, 250.0, 0.0, 320.0, 0.0, 230.0))], ["steel01"])
    e = car.extent([1])
    got = R.front_slice(car, 1, e, BOX)
    assert got is not None and got[0] != 1
    i, se = got
    assert abs((se[2][1] - se[2][0]) - 0.3 * R.UNIT) < 1e-6 and se[2][1] == e[2][1], 'the 0.3 behind its front face'
    tris = car.triangles([i])
    front = [t for t in tris if all(abs(t[2][0][v][2] - 230.0) < 1e-6 for v in t[1])]
    assert len(front) >= 2, 'every triangle of the front face is there'
    thin = model([("window01", 0, box_tris(0, 0.0, 200.0, 100.0, 200.0, 0.0, 10.0))], ["glass01"])
    assert R.front_slice(thin, 1, thin.extent([1]), BOX) == (1, thin.extent([1])), 'a window 0.1 deep is unchanged'


def test_a_deep_wall_thing_with_no_front_is_no_candidate():
    # a hollow frame: only a thin ring of its front outline is drawn, the rest of the front is open
    ring = box_tris(0, 0.0, 250.0, 0.0, 20.0, 200.0, 230.0)
    ring += box_tris(0, 0.0, 250.0, 300.0, 320.0, 0.0, 230.0)       # a bar across the top and bottom, deep: the box is 230 deep and 320 high
    hollow = model([("frame01", 0, ring)], ["steel01"])
    assert R.front_slice(hollow, 1, hollow.extent([1]), BOX) is None
    assert hollow.turned_down and 'K3' in hollow.turned_down[0][1]


def test_a_pane_of_glass_alone_is_no_window():
    frame = box_tris(0, 0.0, 100.0, 0.0, 100.0, 0.0, 5.0)
    glass = box_tris(1, 10.0, 90.0, 10.0, 90.0, 1.0, 2.0)
    mdl = model([("window01", 0, frame), ("window01_glass", 1, glass)], ["wood01", "glass01"])
    lump = 2                                                      # the glass part alone
    assert R.window_with_frame(mdl, lump) == 1, 'the lump of glass is offered as its whole part'
    assert R.window_with_frame(mdl, 1) == 1
    bare = model([("glass_only", 0, box_tris(0, 10.0, 90.0, 10.0, 90.0, 1.0, 2.0))], ["glass01"])
    assert R.window_with_frame(bare, 1) is None


def test_a_flat_sheet_is_no_window():
    """BUG-4cb5a46b (room-back-wall-slot): the volunteer house's window was one flat sheet under a material not named glass: a black square on the wall."""
    sheet = model([("window01_8", 0, box_tris(0, 0.0, 200.0, 0.0, 160.0, 0.0, 0.0)[:2])], ["wood01"])
    assert R.window_with_frame(sheet, 1) is None


def test_an_animated_machine_is_taken_with_its_body():
    """BUG-c0f42b3f: Silph Co.'s machine_anm_03 is panes and a moving picture; its body is machine_body_03 at the same spot."""
    panes = box_tris(0, 0.0, 100.0, 50.0, 100.0, 0.0, 100.0)
    body = box_tris(1, 0.0, 100.0, 0.0, 120.0, 0.0, 100.0)
    mdl = model([("machine_anm_03", 0, panes), ("machine_body_03", 0, body), ("machine_body_04", 0, body)], ["glass02", "machine04"])
    assert R.body_of(mdl, [1]) == body
    assert R.body_of(mdl, [1, 2]) == [] and R.body_of(mdl, [3]) == []


def test_a_pane_whose_picture_is_only_its_animation_is_passed_over(tmp_path):
    two = box_tris(0, 0.0, 100.0, 0.0, 100.0, 0.0, 1.0)[:2]
    mdl = model([("monitor_pic", 0, two)], ["screen01"])
    path = tmp_path / "bin" / "field" / "model" / "r025pc01"
    path.mkdir(parents=True)
    (path / "r025pc01_00.gfbanm").write_bytes(b"x")
    real = R.material_anim.decode
    R.material_anim.decode = lambda data: {"materials": {"screen01": {"Transparent": {}}}}
    try:
        assert R.pane_of_animation(str(tmp_path), mdl, 1) is True
        R.material_anim.decode = lambda data: {"materials": {"screen01": {"Tex01_Translate_U": {}}}}
        assert R.pane_of_animation(str(tmp_path), mdl, 1) is False, 'a picture that only slides is a plain sheet with a picture'
    finally:
        R.material_anim.decode = real
    many = model([("monitor_pic", 0, box_tris(0, 0.0, 100.0, 0.0, 100.0, 0.0, 1.0))], ["screen01"])
    R.material_anim.decode = lambda data: {"materials": {"screen01": {"Transparent": {}}}}
    try:
        assert R.pane_of_animation(str(tmp_path), many, 1) is False, 'more than four triangles is a thing, not a pane'
    finally:
        R.material_anim.decode = real


# ---- K7: a counter has a flat top over most of its plan --------------------------------------------------------------------------------------

def test_a_part_whose_top_covers_almost_none_of_its_plan_is_no_counter():
    # the Safari rest houses' `counter`: ground layers 2000 x 1300 and low panels, no top of a counter's height over its plan
    ground = box_tris(0, 0.0, 2000.0, 0.0, 2.0, 0.0, 1300.0)
    panel = box_tris(0, 900.0, 1000.0, 0.0, 59.0, 500.0, 502.0)
    bad = model([("counter", 0, ground + panel)], ["floor01"])
    # a flat bench 280 x 90 with its top at 65: the top covers the whole plan
    good = model([("counter", 0, box_tris(0, 0.0, 280.0, 0.0, 65.0, 0.0, 90.0))], ["wood01"])
    assert R.top_share(good.triangles([1])) > 0.9
    assert R.top_share(bad.triangles([1])) < R.COUNTER_TOP_MIN
    assert R.is_no_counter(bad, 1) and bad.turned_down and 'K7' in bad.turned_down[0][1]
    assert not R.is_no_counter(good, 1) and not good.turned_down


def test_a_lump_hanging_over_the_piece_in_another_material_is_left_off():
    body = box_tris(0, 0.0, 80.0, 0.0, 110.0, 0.0, 80.0)
    wedge = box_tris(1, 10.0, 60.0, 190.0, 215.0, 10.0, 60.0)          # 0.8 over the body, thin, another material
    two = body + wedge
    items = [(t[0], [t[2][0][v] for v in t[1]]) for t in two]
    gone = R.floating_lumps(items)
    assert gone and all(two[i][0] == 1 for i in gone) and len(gone) == len(wedge)
    assert len(R.without_floating(two)) == len(body)
    # a lamp on a wall piece with nothing else, a lump that stands near the body, a lump of the body's own material: stay
    assert not R.floating_lumps([(t[0], [t[2][0][v] for v in t[1]]) for t in wedge])
    near = body + box_tris(1, 10.0, 60.0, 120.0, 222.0, 10.0, 60.0)
    assert not R.floating_lumps([(t[0], [t[2][0][v] for v in t[1]]) for t in near])
    own = body + box_tris(0, 10.0, 60.0, 180.0, 222.0, 10.0, 60.0)
    assert not R.floating_lumps([(t[0], [t[2][0][v] for v in t[1]]) for t in own])
    crate = body + box_tris(0, 10.0, 60.0, 180.0, 222.0, 10.0, 60.0)     # a crate (0.42 tall) in the air is a crate, not a stray sheet
    assert not R.floating_lumps([(t[0], [t[2][0][v] for v in t[1]]) for t in crate], other_material=False)
    same = body + box_tris(0, 10.0, 60.0, 190.0, 215.0, 10.0, 60.0)       # the wedge's material is the body's own (Cinnabar machine01): left off all the same
    assert R.floating_lumps([(t[0], [t[2][0][v] for v in t[1]]) for t in same], other_material=False)


def facing_quad(mat, x0, x1, y0, y1, z, nz):
    """One flat quad at depth z whose normal is (0, 0, nz): two triangles with their own per-vertex normals (what the game's files carry)."""
    c = [(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)]
    n = [(0.0, 0.0, nz)] * 4
    cols = {0: c}
    return [(mat, (0, 1, 2), cols, n), (mat, (0, 2, 3), cols, n)]


def test_an_elevator_door_whose_leaves_sit_behind_its_frame_is_a_wall_thing():
    # FURNITURE-NOT-DROPPED D: a steel frame on the front plane (a thin ring) with two sliding leaves 0.05 cell behind it, a back plate at the far wall; the leaves face the room
    frame = []
    for x0, x1, y0, y1 in ((0, 250, 0, 20), (0, 250, 300, 320), (0, 20, 0, 320), (230, 250, 0, 320)):
        frame += facing_quad(0, x0, x1, y0, y1, 230.0, 1.0)
    leaves = facing_quad(0, 20, 125, 20, 300, 225.0, 1.0) + facing_quad(0, 125, 230, 20, 300, 225.0, 1.0)
    back = facing_quad(0, 0, 250, 0, 320, 0.0, -1.0)
    door = model([("bm_elevator01", 0, frame + leaves + back)], ["steel01"])
    got = R.front_slice(door, 1, door.extent([1]), BOX)
    assert got is not None and got[0] != 1, 'the leaves face the room: the slice is a candidate'
    assert not door.turned_down
    # the same door with its leaves turned to face the wall (a back face) is still no candidate
    hollow = model([("bm_elevator01", 0, frame + facing_quad(0, 20, 230, 20, 300, 225.0, -1.0) + back)], ["steel01"])
    assert R.front_slice(hollow, 1, hollow.extent([1]), BOX) is None
