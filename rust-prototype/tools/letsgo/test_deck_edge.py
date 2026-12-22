"""BUG-eb16ea34: the S.S. Anne's deck: the sea was a sheet that ended in a straight edge with sky beside it, and the planks laid under walked cells stuck out
past the rail in steps. On a made deck: the sea reaches the horizon on every side and no plank lies outside the rail."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import scene_ground  # noqa: E402
import world_fit  # noqa: E402


def made_deck(path, quads):
    """A made scene: `quads` is [(node name, material name, four corners)]."""
    g = gf2glb.GLB()
    corners_cm = lambda c: [(x * 100, y * 100, z * 100) for x, y, z in c]      # as a converted scene holds them, under a root that scales them to cells
    for name, material, corners in quads:
        mat = g.material(material, None, False, True, (1, 1, 1, 1))
        g.j["meshes"].append(dict(name=name, primitives=[dict(attributes=dict(POSITION=g.acc(corners_cm(corners), "VEC3", minmax=True),
                                                                              TEXCOORD_0=g.acc([(c[0] / 10, c[2] / 10) for c in corners], "VEC2")),
                                                              indices=g.acc([0, 1, 2, 0, 2, 3], "SCALAR", comp=5125, target=34963), material=mat)]))
        g.j["nodes"].append(dict(name=name, mesh=len(g.j["meshes"]) - 1))
    g.j["nodes"].append(dict(name="root", scale=[0.01, 0.01, 0.01], children=list(range(len(g.j["nodes"])))))
    g.j["scenes"][0]["nodes"] = [len(g.j["nodes"]) - 1]
    for k in ("textures", "images"):
        del g.j[k]
    g.save(path)


def flat(x0, x1, z0, z1, y=0.0):
    return [(x0, y, z0), (x0, y, z1), (x1, y, z1), (x1, y, z0)]


def points(path, name):
    return [v for n, _, t in world_fit.glb_triangles(path, materials=True) if name in n for v in t]


def test_the_sea_reaches_the_horizon_on_every_side(tmp_path):
    path = str(tmp_path / "s.glb")
    made_deck(path, [("umi_panel", "sea_com|None", flat(-20, 10, -30, 22, -7.0)), ("umi_panel3", "sea_com|None", flat(10, 70, -30, 22, -7.0)), ("floor", "floor", flat(0, 10, 0, 10))])
    scene_ground.sea_to_horizon(path)
    pts = points(path, "umi_")
    assert min(v[0] for v in pts) <= -400 and max(v[0] for v in pts) >= 400 and min(v[2] for v in pts) <= -400 and max(v[2] for v in pts) >= 400
    assert {round(v[1], 3) for v in pts} == {-7.0}
    assert any(abs(v[0] - 10) < 1e-6 for v in pts), "the seam between two panels stays"
    assert max(v[0] for v in points(path, "floor")) == 10, "only the sea moves"


def test_the_edge_moves_out_to_planks_laid_past_the_deck(tmp_path):
    path = str(tmp_path / "r.glb")
    rim = [(1.0, 0.0, -0.5), (1.0, 0.0, 0.5), (1.0, 0.4, 0.5), (1.0, 0.4, -0.5)]      # a low rim of the hull across the filled cell (1, 0)
    mast = [(1.0, 2.0, -0.5), (1.0, 2.0, 0.5), (1.0, 3.0, 0.5), (1.0, 3.0, -0.5)]
    made_deck(path, [("body_white", "hull", rim), ("mast", "hull", mast), ("deck_ground_fill", "wood", flat(0.5, 1.5, -0.5, 0.5))])
    walk, floored = {(0, 0), (1, 0)}, set()
    sides = scene_ground.deck_edge(path, [(1, 0)], walk, floored, 0, (0, 0), 0.0)
    assert sides == 3, "every side but the one on the walkable cell (0, 0)"
    board = points(path, "deck_edge")
    assert min(v[0] for v in board) >= 0.49 and max(v[0] for v in board) <= 1.5 + 0.15 and max(v[1] for v in board) <= 0.31
    assert not any(0.6 < v[0] < 1.4 and abs(v[2]) < 0.4 for v in board), "the board stands outside the planks, not on them"
    assert not [v for v in points(path, "body_white") if 0.05 < v[1]], "the old rim no longer crosses the planks"
    assert len(points(path, "mast")) == 6, "what stands above stays"


def test_a_half_covered_cell_beside_the_sea_is_planked_whole_and_the_old_rim_cut(tmp_path):
    """S.S. Anne, west side: the model's deck ends on a slant; a cell it covered half of got no planks, kept the rim across it and showed the sea."""
    path = str(tmp_path / "h.glb")
    rim = [(1.2, 0.0, -0.5), (1.2, 0.0, 0.5), (1.2, 0.3, 0.5), (1.2, 0.3, -0.5)]
    made_deck(path, [("body_white", "hull", rim), ("floor", "wood", flat(-0.5, 1.2, -0.5, 0.5))])
    said = []
    filled, _, laid = scene_ground.lay_deck(path, {(0, 0), (1, 0)}, 0, (0, 0), 0.0, sea=1, log=said.append)
    assert [tuple(c) for c, _, _ in filled] == [(1, 0)]
    assert laid() == {(0, 0), (1, 0)}
    assert not [v for v in points(path, "body_white") if 0.05 < v[1]], "the old rim no longer crosses the planks"
    assert points(path, "deck_edge") and "side(s)" in said[0]
    made_deck(path, [("body_white", "hull", rim), ("floor", "wood", flat(-0.5, 1.2, -0.5, 0.5))])
    assert scene_ground.lay_deck(path, {(0, 0), (1, 0)}, 0, (0, 0), 0.0, sea=0, log=said.append)[0] == [], "away from the sea half a cell is ground"


def test_planks_past_the_deck_are_railed_whatever_fire_red_draws_beyond():
    import import_letsgo_rooms as R
    walk, hull = {(0, 0), (1, 0)}, lambda c: "hull"
    assert R.rail_edges(walk, set(), hull, []) == []
    edges = R.rail_edges(walk, set(), hull, [], filled={(1, 0)}, floored={(1, 1)})
    assert edges == [[1, 0, 0], [1, 0, 1]], edges


def test_no_second_rail_stands_on_planks_that_run_to_the_decks_own():
    """BUG-eb16ea34 (seen 12-22): rail pieces stood loose across the planks, a cell or two inside the model's rail."""
    import import_letsgo_rooms as R
    walk, railing = {(0, 0)}, lambda c: "railing"
    own = [(2.5, z / 4) for z in range(-2, 3)]      # the model's rail two cells east
    east = lambda edges: [e for e in edges if e[2] == 1]
    assert east(R.rail_edges(walk, set(), railing, own, floored={(1, 0), (2, 0)})) == []
    assert east(R.rail_edges(walk, set(), railing, own)) == [[0, 0, 1]], "no planks past the edge: the edge is railed"
    assert east(R.rail_edges(walk, set(), railing, [], floored={(1, 0)})) == [[0, 0, 1]], "no rail of the model's further out: ours"


def test_the_scene_is_cut_over_a_barrel_the_cabin_would_hide():
    """BUG-eb16ea34: FireRed's barrel at (15, 6) stood inside the cabin's wall."""
    import import_letsgo_rooms as R
    pieces = [dict(part="made:barrel", cells=[[1, 1]]), dict(part="made:porthole", cells=[[2, 1]]), dict(part="made:crate", cells=[[9, 9]])]
    assert R.niche_cells(pieces, {(1, 2), (2, 2)}) == {(1, 1)}
