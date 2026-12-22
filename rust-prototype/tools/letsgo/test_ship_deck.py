"""BUG-eb16ea34 (design SSANNE-DECK-1222): the S.S. Anne's deck is built on FireRed's own cells, not Let's Go's ship cut where the two differ. On a made-up map:
nothing is planked or railed where no one walks, the rail is one straight line, the cabin is whole, and nothing stands where RED walks."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

M_ROWS = ["WWWWXXXXXXXX",
          "WWWWX...XX..",
          "WWX......X..",
          "WWWWX...XX..",
          "WWWWXRRRRRRR",
          "WWWWXXXXXXXX"]
W, H = 12, 6
M = {"tiles": ["".join("." if ch == "." else "X" for ch in row) for row in M_ROWS], "warps": [{"at": [8, 2]}]}


def kind_at(c):
    ch = M_ROWS[c[1]][c[0]] if 0 <= c[1] < H and 0 <= c[0] < W else None
    return {"W": "sea", "R": "railing"}.get(ch)


WALKED = {(3, 2), (4, 2), (5, 2), (6, 2), (7, 2), (8, 2), (5, 1), (6, 1), (7, 1), (5, 3), (6, 3), (7, 3)}
CABIN = {(8, 1), (9, 1), (10, 1), (11, 1), (9, 2), (10, 2), (11, 2), (8, 3), (9, 3), (10, 3), (11, 3)}
OUTLINE = [(2.5, 1.5), (4.5, 0.5), (11.5, 0.5), (11.5, 4.5), (4.5, 4.5), (2.5, 2.5)]


def deck():
    import ship_deck as S
    floor = S.floor_cells(M, [], {}, kind_at)
    cabin = S.cabin_cells(M, floor, kind_at)
    poly, opened = S.run_on(S.outline(floor | cabin), W, H)
    return S, floor, cabin, poly, opened


def test_walked_is_what_the_warps_reach():
    import ship_deck as S
    got = S.walked(M)
    assert got == WALKED, "the six '.' cells at the east no one reaches get no planks and no rail"


def test_the_cabin_has_floor_west_and_floor_south_of_it():
    S, floor, cabin, _, _ = deck()
    assert cabin == CABIN
    assert (8, 2) in floor, "the doorway's recess is floor"


def test_the_outline_is_one_straight_sided_hull_that_runs_on_east():
    S, floor, cabin, poly, opened = deck()
    assert S.outline(floor | cabin) == OUTLINE
    assert poly == [(2.5, 1.5), (4.5, 0.5), (41.5, 0.5), (41.5, 4.5), (4.5, 4.5), (2.5, 2.5)]
    assert opened == [2], "the side on the map's east edge is open"


def test_the_rail_is_one_line_with_a_corner_only_at_the_hulls_turns():
    S, floor, cabin, poly, opened = deck()
    lines = S.rail_lines(poly, opened, cabin)
    assert lines == [[(7.5, 0.5), (4.5, 0.5), (2.5, 1.5), (2.5, 2.5), (4.5, 4.5), (41.5, 4.5)]]
    for a, b in zip(lines[0], lines[0][1:]):
        for k in range(21):
            x, z = a[0] + (b[0] - a[0]) * k / 20, a[1] + (b[1] - a[1]) * k / 20
            assert not any(abs(x - cx) < 0.3 and abs(z - cz) < 0.3 for cx, cz in WALKED), (x, z)


def test_the_cabin_is_runs_of_columns():
    S, floor, cabin, poly, _ = deck()
    assert S.cabin_runs(cabin, poly) == [(7.5, 8.5, 0.5, 1.5), (7.5, 8.5, 2.5, 3.5), (8.5, 41.5, 0.5, 3.5)]


def test_offset_moves_every_side_out():
    S, _, _, poly, _ = deck()
    out = S.offset([(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)], 0.25)
    assert [(round(x, 6), round(z, 6)) for x, z in out] == [(-0.25, -0.25), (2.25, -0.25), (2.25, 2.25), (-0.25, 2.25)]


def test_the_lounger_lies_along_its_two_cells_with_its_back_at_the_head(tmp_path):
    import import_letsgo_rooms as R
    import world_fit
    out = str(tmp_path / "l.glb")
    R.lounger_piece(out, 1.92, 0.92)
    tris = world_fit.glb_triangles(out, materials=True)
    xs = [v[0] for _, _, t in tris for v in t]
    assert max(xs) - min(xs) >= 1.8
    back = [v for n, m, t in tris if "back" in str(n) + str(m) for v in t]
    assert back and min(v[0] for v in back) > 0.3


# Test 7: the room step to its end. M as FireRed's data holds it (metatile 001 sea, 002 the plank strip, 003 hull), with a made scene of the parts it uses.
TABLE = {"rows": [{"tileset": "T", "ids": [i], "kind": k} for i, k in (("001", "sea"), ("002", "railing"), ("003", "ship hull"), ("004", "pier"))]}


def fr_map():
    ids = {"W": 1, "R": 2}
    return dict(M, source="Made_Deck", tilesets=["T", "T"], cells=[ids.get(ch, 3) for row in M_ROWS for ch in row], behaviors=[0] * (W * H))


def box(name, material, x0, x1, y0, y1, z0, z1):
    """A box as `made_deck` quads."""
    f = lambda a, b, c, d: (name, material, [a, b, c, d])
    p = lambda x, y, z: (x, y, z)
    return [f(p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1), p(x1, y1, z0)),
            f(p(x0, y0, z0), p(x1, y0, z0), p(x1, y1, z0), p(x0, y1, z0)), f(p(x1, y0, z1), p(x0, y0, z1), p(x0, y1, z1), p(x1, y1, z1)),
            f(p(x0, y0, z1), p(x0, y0, z0), p(x0, y1, z0), p(x0, y1, z1)), f(p(x1, y0, z0), p(x1, y0, z1), p(x1, y1, z1), p(x1, y1, z0))]


def run_room(tmp_path, fr):
    import shutil
    from unittest import mock
    import import_letsgo_rooms as R
    import world_fit
    from test_deck_edge import flat, made_deck
    from test_scene_pieces import KINDS
    made = str(tmp_path / "made.glb")
    made_deck(made, [("umi_panel", "sea_com|None", flat(-20, 40, -30, 30, -7.0)), ("t_ship_floor_001", "planks", flat(0, 14, -3, 8, 0.0))]
              + box("bollard02_ship", "rope", 4, 8, -7.0, -6.0, -30, -10) + box("t_ship_handrail_001", "rail", 0, 3, 0.9, 1.09, -2.9, -2.7)
              + box("t_ship_handrail_001", "rail", 0, 3, 0.9, 1.09, 7.7, 7.9) + box("body_white", "hull", 0, 14, -6.0, 5.0, -3.2, -3.1))

    def convert(mdl, texdir, dst, root=None, **kw):
        shutil.copyfile(made, dst)
    dest, work = str(tmp_path / "dest"), str(tmp_path / "work")
    os.makedirs(dest)
    os.makedirs(work)
    room = {"map": "Made_Deck", "letsgo": "t/t"}
    with mock.patch.object(R.gf2glb, "convert", convert), mock.patch.object(R, "textures_for", lambda *a, **k: None):
        entry = R.scene_room("romfs", room, fr, dest, work, lambda *a: None, [], TABLE, kinds=KINDS)
    return entry, dest


def test_the_room_step_runs_to_its_end_and_builds_the_deck_on_the_cells(tmp_path):
    import world_fit
    entry, dest = run_room(tmp_path, fr_map())
    scene = os.path.join(dest, "Made_Deck_scene.glb")
    left = {str(n).split("/")[-1] for n, _, _ in world_fit.glb_triangles(scene, materials=True)}
    assert all(("umi_panel" in n or "bollard" in n) for n in left) and left, left
    assert entry["scene"]["without_ground"] == 0 and "rail_edges" not in entry["scene"]
    kinds = [e["kind"] for e in entry["deck_pieces"]]
    assert (kinds.count("ship"), kinds.count("railing"), kinds.count("cabin")) == (1, 1, 3)
    assert sorted(e["cut"] for e in entry["deck_pieces"] if e["kind"] == "cabin") == [[7.5, 0.5, 8.5, 1.5], [7.5, 2.5, 8.5, 3.5], [8.5, 0.5, 41.5, 3.5]]
    files = {e["kind"]: os.path.join(dest, os.path.basename(e["path"])) for e in entry["deck_pieces"]}
    assert all(os.path.exists(os.path.join(dest, os.path.basename(e["path"]))) for e in entry["deck_pieces"])
    tris = lambda path: [t for _, _, t in world_fit.glb_triangles(path, materials=True)]
    ship = tris(files["ship"])
    planks = [t for t in ship if all(abs(v[1]) < 1e-6 for v in t)]

    def on(p, t):
        s = [(t[(k + 1) % 3][0] - t[k][0]) * (p[1] - t[k][2]) - (t[(k + 1) % 3][2] - t[k][2]) * (p[0] - t[k][0]) for k in range(3)]
        return all(x >= -1e-6 for x in s) or all(x <= 1e-6 for x in s)
    for x, z in WALKED:
        for p in ((x - .5, z - .5), (x + .5, z - .5), (x - .5, z + .5), (x + .5, z + .5)):
            assert any(on(p, t) for t in planks), (x, z, p)
    line = [(7.5, 0.5), (4.5, 0.5), (2.5, 1.5), (2.5, 2.5), (4.5, 4.5), (41.5, 4.5)]

    def far(p, a, b):
        dx, dz = b[0] - a[0], b[1] - a[1]
        k = max(0.0, min(1.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / (dx * dx + dz * dz)))
        return ((p[0] - a[0] - k * dx) ** 2 + (p[1] - a[1] - k * dz) ** 2) ** 0.5
    rail = tris(files["railing"])
    assert rail and all(min(far((v[0], v[2]), a, b) for a, b in zip(line, line[1:])) <= 0.25 for t in rail for v in t)
    standing = [v for e in entry["deck_pieces"] if e["kind"] in ("ship", "railing", "cabin") for t in tris(os.path.join(dest, os.path.basename(e["path"]))) for v in t]
    bad = [v for v in standing if 0.05 < v[1] < 2.0 and any(abs(v[0] - x) < 0.3 and abs(v[2] - z) < 0.3 for x, z in WALKED)]
    assert not bad, bad[:4]
    import ship_deck as S
    out = S.offset(OUTLINE[:2] + [(41.5, 0.5), (41.5, 4.5), (4.5, 4.5), (2.5, 2.5)], 0.2)
    assert all(on_poly((v[0], v[2]), out) for t in planks for v in t), "no plank past the outline"


def on_poly(p, poly):
    s = [(b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) for a, b in zip(poly, poly[1:] + poly[:1])]
    return all(x >= -1e-6 for x in s) or all(x <= 1e-6 for x in s)


def test_a_made_file_carries_only_the_pictures_its_faces_draw():
    import ship_deck_glb as D
    j = {"materials": [{"name": "m%d" % i, "pbrMetallicRoughness": {"baseColorTexture": {"index": i}}} for i in range(3)],
         "textures": [{"source": i, "sampler": 0} for i in range(3)], "images": [{"n": i} for i in range(3)], "samplers": [{}]}
    out, prims = D._only_used(j, [(2, ["POSITION"], [3], [1]), (0, ["POSITION"], [3], [])])
    assert out["images"] == [{"n": 2}] and [m["name"] for m in out["materials"]] == ["m2"]
    assert out["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["index"] == 0 and prims[0][0] == {"material": 0}


def test_each_cargo_stack_is_its_own_box():
    import import_letsgo_rooms as R
    plan = [{"kind": "crates", "cells": [[15, 12], [15, 13]], "size": [0.92, 1.92], "side": "north"}, {"kind": "table", "cells": [[8, 7]], "size": [0.92, 0.92]}]
    got = R._one_stack_a_cell(plan)
    assert [(r["kind"], r["cells"], r["size"]) for r in got] == [("crates", [[15, 12]], [0.92, 0.92]), ("crates", [[15, 13]], [0.92, 0.92]), ("table", [[8, 7]], [0.92, 0.92])]
    assert got[0]["side"] == "north"


def test_the_pier_firered_draws_reaches_the_ships_side(tmp_path):
    import world_fit
    fr = fr_map()
    for x in range(4):
        fr["cells"][x] = 4
    entry, dest = run_room(tmp_path, fr)
    pier = [e for e in entry["deck_pieces"] if e["kind"] == "pier"]
    assert len(pier) == 1
    tris = [t for _, _, t in world_fit.glb_triangles(os.path.join(dest, os.path.basename(pier[0]["path"])), materials=True)]
    top = [t for t in tris if all(abs(v[1] + 6.0) < 1e-6 for v in t)]

    def on(p, t):
        s = [(t[(k + 1) % 3][0] - t[k][0]) * (p[1] - t[k][2]) - (t[(k + 1) % 3][2] - t[k][2]) * (p[0] - t[k][0]) for k in range(3)]
        return all(x >= -1e-6 for x in s) or all(x <= 1e-6 for x in s)
    # the kept pier ends north of the ship: the made stretch carries it on at its own height to the hull's side, over every column of FireRed's pier cells
    end = -10 + entry["scene"]["at"][2]
    z = end + 0.1
    while z < 0.5 - 0.2:
        for x in range(4):
            assert any(on((x, z), t) for t in top), (x, z)
        z += 0.5
    assert max(v[2] for t in tris for v in t) <= 0.5 - 0.17 + 1e-6, "not into the hull"
